import 'dart:typed_data';

import 'package:flutter/services.dart' show Clipboard, ClipboardData;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';
import 'package:reev_git/reev_git.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;

import '../screens/git_screen.dart';
import '../screens/session_pane_registry.dart';
import '../screens/session_screen.dart';
import '../screens/active_composer_base.dart';
import 'bash_output_pane.dart';
import 'browser_pane.dart';
import 'plugins/plugin_pane_host.dart';
import 'plan_pane.dart';
import 'package:reev_state/reev_state.dart' as rs;
import 'app_state.dart';
import 'host_services.dart';
import 'worktree_service.dart';
import 'media_preview_host.dart';
import 'hub_error_text.dart';
import 'all_files_access.dart';
import 'files_ops.dart';
import 'file_image_preview.dart';
import 'doc_preview_host.dart';
import 'pdf_render_preview.dart';
import 'runtime_channel.dart';
import 'package:reev_doc_preview/reev_doc_preview.dart' show DocumentPreviewPane;
import 'host_watcher.dart';
import 'terminal_view.dart';
import 'services.dart';
import 'side_pane_drawer.dart';
import 'subagent_directory_pane.dart';
import 'subagents_hub.dart';
import 'package:reev_screens/reev_screens.dart';
import 'package:reev_git/reev_git.dart'
    show
        GitChangeSectionId,
        GitChangeSourceId,
        GitFileChange,
        GitStrings,
        GitWorktreeController,
        showGitWorktreeSheet;

import '../l10n/app_localization.dart';
import '../l10n/package_strings.dart';
import 'diff_pane.dart';
import 'code_pane.dart';
import 'history_pane.dart';
import 'graph_pane.dart';
import 'conflict_pane.dart';
import 'blame_pane.dart';
import 'slots.dart';

/// Kinds of tab the app can host in the side pane today.
///
/// The reference has twenty-five (lib/workspaceSidePane.ts:584-608, dispatched in
/// AnimatedSidePanePanel.tsx:1197-1481). Ours is that set renamed, split, and cut down: files,
/// review, plan, bashOutput, selectionChat, subagent, plugin and other are the reference's
/// file-manager, git, plan-detail, bash-output, selection-side-chat, subagent-session, plugin-ui
/// and new-tab; history, graph, conflict and blame are tabs we split out of its single git kind,
/// and diff out of its single code-viewer kind. Thirteen reference kinds have no counterpart here
/// (browser-use, browser-permissions, web-view, treemapping, whiteboard, model-trajectory,
/// plugin-market, developer-tools, and the five workflow kinds), and none of them is a placeholder
/// in this enum: a kind that is not in the list below does not exist as a tab at all.
enum PaneTabKind { files, review, terminal, diff, code, history, graph, conflict, blame, browser, plan, bashOutput, selectionChat, subagent, subagentDirectory, plugin, other }

/// Kinds whose body renders real content. [PaneTabKind.other] is deliberately absent: it is the
/// new-tab launcher when untitled and an "unavailable" stub when it carries a title, which is why
/// the launcher filters its rows on this set rather than on a per-row flag. The equality test in
/// test/side_pane_kind_surface_test.dart requires this set to be the enum minus `other`, so a new
/// kind forces a decision instead of defaulting into the launcher.
const Set<PaneTabKind> paneKindsWithRealContent = {
  PaneTabKind.files,
  PaneTabKind.review,
  PaneTabKind.terminal,
  PaneTabKind.diff,
  PaneTabKind.code,
  PaneTabKind.history,
  PaneTabKind.graph,
  PaneTabKind.conflict,
  PaneTabKind.blame,
  PaneTabKind.browser,
  PaneTabKind.plan,
  PaneTabKind.bashOutput,
  PaneTabKind.selectionChat,
  PaneTabKind.subagent,
  PaneTabKind.subagentDirectory,
  PaneTabKind.plugin,
};

class PaneTab {
  const PaneTab(this.id, this.kind, this.title,
      {this.path,
      this.sessionId,
      this.toolCallId,
      this.workId,
      this.initialMarkdown,
      this.changeSource = GitChangeSourceId.unstaged});
  final String id;
  final PaneTabKind kind;
  final String title;
  final String? path;

  /// Diff tabs only: which source the file's patch is read from. It defaults
  /// to the working tree because that is the source the git pane opens on;
  /// every diff tab the app builds goes through [PaneTab.diff], which names
  /// the source it came from.
  final GitChangeSourceId changeSource;

  /// The diff tab a changed file opens. One tab per file and source, so
  /// re-opening the same file focuses its tab instead of stacking a second
  /// copy of the same diff.
  factory PaneTab.diff(GitFileChange change) =>
      PaneTab.diffFor(change.path, gitSourceForSection(change.section));

  /// The diff tab for one path and source: what a changed file opens, and
  /// what a code tab goes back to.
  factory PaneTab.diffFor(String path, GitChangeSourceId source) => PaneTab(
        'diff:${source.name}:$path',
        PaneTabKind.diff,
        _fileName(path),
        path: path,
        changeSource: source,
      );

  /// The conflict tab a conflicted file opens. Conflict resolution is ours,
  /// not the original app's, so a conflicted file gets its own tab instead of
  /// the diff tab that would only show its markers as text.
  factory PaneTab.conflict(String path) => PaneTab(
        'conflict:$path',
        PaneTabKind.conflict,
        _fileName(path),
        path: path,
      );

  /// The blame tab a file opens. One tab per file.
  factory PaneTab.blame(String path) => PaneTab(
        'blame:$path',
        PaneTabKind.blame,
        _fileName(path),
        path: path,
      );

  static String _fileName(String path) {
    final p = path.replaceAll('\\', '/');
    final i = p.lastIndexOf('/');
    return i < 0 ? p : p.substring(i + 1);
  }

  /// The code tab a file opens in. It remembers which diff it was opened
  /// from, so "view diff" goes back to that diff rather than to whichever
  /// source happens to be first.
  factory PaneTab.code(String path, {GitChangeSourceId source = GitChangeSourceId.unstaged}) =>
      PaneTab(
        'code:$path',
        PaneTabKind.code,
        _fileName(path),
        path: path,
        changeSource: source,
      );

  /// Plan-detail tabs: the owning conversation and its plan tool call
  /// (original PlanDetailSidePaneTab). [initialMarkdown] is the fallback
  /// shown until the live snapshot resolves.
  final String? sessionId;
  final String? toolCallId;

  /// The background work a bash-output tab is about (`PaneTabKind.bashOutput`).
  ///
  /// It is the tab's identity as well as its subject: the id is
  /// `bash.<workId>`, and `PaneTabsNotifier.open` keeps one tab per id, so a
  /// second open focuses the first rather than stacking a duplicate. That is
  /// safe here only because nothing about a work id changes - the command
  /// cannot change under it. `open` does NOT refresh an existing tab's title
  /// or fields, so anything keyed on live state would keep a stale title.
  final String? workId;

  final String? initialMarkdown;

  SidePaneTab toStrip() => SidePaneTab(
        id: id,
        type: switch (kind) {
          PaneTabKind.files => SidePaneTabType.fileManager,
          PaneTabKind.review => SidePaneTabType.git,
          PaneTabKind.diff => SidePaneTabType.diff,
          PaneTabKind.code => SidePaneTabType.codeViewer,
          PaneTabKind.history => SidePaneTabType.git,
          PaneTabKind.graph => SidePaneTabType.git,
          PaneTabKind.conflict => SidePaneTabType.git,
          PaneTabKind.blame => SidePaneTabType.git,
          // The untitled "other" tab is the new-tab picker: strip label and
          // icon come from the new-tab fallback, never the code-viewer one.
          PaneTabKind.other => title.isEmpty
              ? SidePaneTabType.newTab
              : SidePaneTabType.other,
          _ => SidePaneTabType.other,
        },
        title: title,
        icon: switch (kind) {
          PaneTabKind.terminal => Icons.terminal,
          PaneTabKind.bashOutput => Icons.terminal,
          PaneTabKind.browser => Icons.language,
          _ => null,
        },
        sourcePath: path,
      );
}

/// The absolute path a pane tab needs, for a path a tool row carries.
///
/// [PaneTab.code] takes an absolute path and nothing downstream resolves a
/// relative one (code_pane.dart:30-31, and the host stats the string as given),
/// so the join to the session's workspace root happens here, once. A relative
/// path with no root to join to yields null: a tab that can only fail to load
/// is worse than no tab.
String? absoluteFilePath(String path, String workspacePath) {
  final p = path.trim();
  if (p.isEmpty) return null;
  if (p.startsWith('/') || RegExp(r'^[A-Za-z]:[\\/]').hasMatch(p)) return p;
  final root = workspacePath.trim();
  if (root.isEmpty) return null;
  final rel = p.startsWith('./') ? p.substring(2) : p;
  final sep = root.endsWith('/') || root.endsWith('\\') ? '' : '/';
  return '$root$sep$rel';
}

/// The tab a change opens from the git pane: a conflicted file gets the
/// conflict view, because the diff tab only shows its markers as text and
/// offers nothing that resolves them; every other change opens its diff.
PaneTab tabForChange(GitFileChange change) =>
    change.section == GitChangeSectionId.conflicted
    ? PaneTab.conflict(change.path)
    : PaneTab.diff(change);

class PaneTabsState {
  const PaneTabsState(
      {this.tabs = const [PaneTab('files', PaneTabKind.files, '')],
      this.activeId = 'files',
      this.closed = const [],
      this.overview = false});
  final List<PaneTab> tabs;
  final String? activeId;
  final List<PaneTab> closed;
  final bool overview;
}

class PaneTabsNotifier extends StateNotifier<PaneTabsState> {
  PaneTabsNotifier() : super(const PaneTabsState());

  PaneTabsState _s(List<PaneTab> t, String? a,
          {List<PaneTab>? closed, bool overview = false}) =>
      PaneTabsState(
          tabs: t, activeId: a, closed: closed ?? state.closed, overview: overview);

  void open(PaneTab tab) {
    final has = state.tabs.any((t) => t.id == tab.id);
    state = _s(has ? state.tabs : [...state.tabs, tab], tab.id,
        closed: state.closed.where((t) => t.id != tab.id).toList());
  }

  void activate(String id) => state = _s(state.tabs, id);

  /// Moves the tab [id] to where [overId] sits, keeping every other tab's order
  /// and leaving the active tab alone: a reorder is not an activation. Same
  /// splice as the copy (reorderSidePaneTab, workspaceSidePane.ts:2399-2420 @
  /// REEV archive 2026-12-01, copy c7735821): both indices come from the list
  /// before the removal, and an unknown or identical id changes nothing.
  void reorder(String id, String overId) {
    if (id == overId) return;
    final from = state.tabs.indexWhere((t) => t.id == id);
    final to = state.tabs.indexWhere((t) => t.id == overId);
    if (from < 0 || to < 0) return;
    final next = [...state.tabs];
    final moved = next.removeAt(from);
    next.insert(to, moved);
    state = _s(next, state.activeId);
  }

  void close(String id) {
    final i = state.tabs.indexWhere((t) => t.id == id);
    if (i < 0) return;
    final t = state.tabs[i];
    final rest = [...state.tabs]..removeAt(i);
    final next = state.activeId != id
        ? state.activeId
        : rest.isEmpty
            ? null
            : rest[(i - 1).clamp(0, rest.length - 1)].id;
    state = _s(rest, next,
        closed: [t, ...state.closed.where((c) => c.id != id)].take(10).toList());
  }

  void closeOthers(String id) {
    final keep = state.tabs.where((t) => t.id == id).toList();
    final gone = state.tabs.where((t) => t.id != id);
    state = _s(keep, id, closed: [...gone, ...state.closed].take(10).toList());
  }

  void closeAll() => state =
      _s(const [], null, closed: [...state.tabs, ...state.closed].take(10).toList());

  void add() => open(const PaneTab('new', PaneTabKind.other, ''));

  /// Opens (or focuses) the plugin/MCP-app pane for [scopeId]
  /// (`tool:<toolCallId>` or `surface:<surfaceId>` per ext delta-30).
  void openPlugin(String scopeId, String title) =>
      open(PaneTab(scopeId, PaneTabKind.plugin, title));

  void toggleOverview() => state = PaneTabsState(
      tabs: state.tabs,
      activeId: state.activeId,
      closed: state.closed,
      overview: !state.overview);
}

final paneTabsProvider =
    StateNotifierProvider<PaneTabsNotifier, PaneTabsState>((_) => PaneTabsNotifier());

/// Active workspace path, null when no workspace is active.
final activeWorkspacePathProvider = Provider<String?>((ref) {
  // A folder picked in the composer is the active root for the Files panel.
  final picked = ref.watch(activeComposerBaseProvider)?.workspace.path;
  if (picked != null && picked.isNotEmpty) return picked;
  final id = ref.watch(activeWorkspaceIdProvider);
  if (id == null) return null;
  return ref
      .watch(workspaceEntriesProvider)
      .where((w) => w.workspaceKey == id)
      .firstOrNull
      ?.workspacePath;
});

/// A path the Files tab should open and reveal, set by whatever wants a file
/// shown there (today: a changed file's "Reveal in file tree" row). The tab
/// consumes it and clears it, so a reveal is an event rather than a stored
/// selection that would re-fire on every rebuild.
final fileTreeRevealProvider = StateProvider<String?>((ref) => null);

/// File-tree backend over host/file/readdir + host/git; null (empty state)
/// until a WS transport and an active workspace both exist.
final fileTreeSourceProvider = Provider<FileTreeDataSource?>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  final ws = ref.watch(activeWorkspacePathProvider);
  if (rpc == null || ws == null) return null;
  return RpcFileTreeSource(rpc, ws);
});

/// Git backend over host/git/*; null until a WS transport is connected.
final gitServiceProvider = Provider<GitService?>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  return rpc == null ? null : RpcGitService(rpc);
});

/// Side pane content: tab strip + active tab body (original PreviewPane).
class WorkspaceSidePane extends ConsumerWidget {
  const WorkspaceSidePane({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final st = ref.watch(paneTabsProvider);
    final n = ref.read(paneTabsProvider.notifier);
    final ar = Localizations.localeOf(context).languageCode == 'ar';
    final strings = explorerStringsOf(context.r);
    final colors = context.colors;
    final active = st.tabs.where((t) => t.id == st.activeId).firstOrNull;
    final r = context.r;
    final full = ref.watch(paneFullscreenProvider);
    return Column(children: [
      // One header row: tab strip + fullscreen + close (44px hit, 32px look).
      Stack(children: [
        PositionedDirectional(
          start: 0,
          end: 0,
          bottom: 0,
          child: SizedBox(
              height: 1, child: ColoredBox(color: colors.border)),
        ),
        Row(children: [
          Expanded(
            child: SidePaneTabBar(
              tabs: [for (final t in st.tabs) t.toStrip()],
              activeId: st.activeId,
              strings: strings,
              onActivate: n.activate,
              onClose: n.close,
              onCloseOthers: n.closeOthers,
              onCloseAll: n.closeAll,
              onAdd: n.add,
              onOverview: n.toggleOverview,
              onReorder: n.reorder,
            ),
          ),
          PaneRoundButton(
            k: 'paneFullscreen',
            icon: full ? Icons.close_fullscreen : Icons.open_in_full,
            label: full ? r.sidePaneFullViewExit : r.sidePaneFullViewEnter,
            onTap: () =>
                ref.read(paneFullscreenProvider.notifier).state = !full,
          ),
          PaneRoundButton(
            k: 'paneClose',
            icon: Icons.close,
            label: r.commonClose,
            onTap: () => ref.read(chromeProvider.notifier).closeOverlays(),
          ),
          const SizedBox(width: 2),
        ]),
      ]),
      Expanded(
        child: st.overview
            ? Align(
                alignment: AlignmentDirectional.topStart,
                child: SidePaneTabOverview(
                  openTabs: [for (final t in st.tabs) t.toStrip()],
                  closedTabs: [for (final t in st.closed) t.toStrip()],
                  strings: strings,
                  activeId: st.activeId,
                  onSelectOpen: n.activate,
                  onReopen: (id) =>
                      n.open(st.closed.firstWhere((t) => t.id == id)),
                  onCloseOpen: n.close,
                ),
              )
            : ColoredBox(
                color: colors.background,
                child: active == null
                    ? _NewTab(strings: strings, ar: ar)
                    : _Body(tab: active, strings: strings, ar: ar),
              ),
      ),
    ]);
  }
}

class _Body extends ConsumerWidget {
  const _Body({required this.tab, required this.strings, required this.ar});
  final PaneTab tab;
  final ExplorerStrings strings;
  final bool ar;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final slots = ReevSlotsScope.of(context);
    final ws = _workspacePath(ref);
    // Keep the workspace file-watcher alive while the pane is shown.
    ref.watch(hostWatcherProvider);
    switch (tab.kind) {
      case PaneTabKind.files:
        return _Files(strings: strings, workspacePath: ws);
      case PaneTabKind.review:
        if (slots.git != null) return slots.git!(context);
        return ws == null
            ? _Stub(ScreensL10n.of(context).sidePaneNoWorkspace)
            : GitScreen(
                workspacePath: ws,
                service: ref.watch(gitServiceProvider) ??
                    const UnimplementedGitService(),
                // The pane's "open file" action: the changed file's diff, in
                // its own tab. Without this the action is not even drawn.
                onOpenFile: (change) =>
                    ref.read(paneTabsProvider.notifier).open(tabForChange(change)),
                onOpenHistory: () => ref.read(paneTabsProvider.notifier).open(
                      PaneTab(
                        'history',
                        PaneTabKind.history,
                        GitStrings.of(context).t('git.history.title'),
                      ),
                    ),
                // The change menu's "Reveal in file tree": show the file in
                // the Files tab, which expands its ancestors to reach it.
                onRevealInFileTree: (change) {
                  final p = change.path;
                  final abs = p.startsWith('/') ? p : '$ws/$p';
                  ref.read(fileTreeRevealProvider.notifier).state = abs;
                  ref
                      .read(paneTabsProvider.notifier)
                      .open(const PaneTab('files', PaneTabKind.files, ''));
                },
                onOpenGraph: () => ref.read(paneTabsProvider.notifier).open(
                      PaneTab(
                        'graph',
                        PaneTabKind.graph,
                        GitStrings.of(context).t('gitGraph.title'),
                      ),
                    ),
                // The worktree sheet: git worktree add/remove, and opening one
                // makes it the active root the same way a picked folder does.
                onOpenWorktrees: () {
                  final rpc = ref.read(hostRpcProvider);
                  final strings = GitStrings.of(context);
                  final controller = GitWorktreeController(
                    service: rpc == null
                        ? const UnimplementedWorktreeService()
                        : worktreeService(rpc),
                    workspacePath: ws,
                    strings: strings,
                  );
                  showGitWorktreeSheet(
                    context,
                    controller: controller,
                    strings: strings,
                    onOpen: (path) {
                      Navigator.of(context).maybePop();
                      // A worktree lives on the same host as the repository it
                      // belongs to, so host and identity come from the workspace
                      // this pane is showing, exactly as the sidebar does when a
                      // project is opened. A repository with no entry yet falls
                      // back to local.
                      final entry = ref
                          .read(workspaceEntriesProvider)
                          .where(
                            (w) =>
                                w.workspaceKey ==
                                ref.read(activeWorkspaceIdProvider),
                          )
                          .firstOrNull;
                      final host = entry?.host ?? 'local';
                      ref.read(activeComposerBaseProvider.notifier).state = (
                        workspace: rs.WorkspaceKey(
                          path,
                          identity: entry?.workspaceIdentity ?? '',
                          authority: host,
                        ),
                        scope: rs.ComposerScope('mobile', host),
                      );
                    },
                  ).whenComplete(controller.dispose);
                },
              );
      case PaneTabKind.terminal:
        if (slots.terminal != null) return slots.terminal!(context);
        return ws == null
            ? _Stub(ScreensL10n.of(context).sidePaneNoWorkspace)
            : TerminalView(workspacePath: ws);
      case PaneTabKind.diff:
        {
          final slot = slots.diff;
          if (slot != null) return slot(context, tab.path ?? '');
          final path = tab.path;
          if (ws == null || path == null || path.isEmpty) {
            return _Stub(ScreensL10n.of(context).sidePaneNoWorkspace);
          }
          return DiffPane(
            path: path,
            changeSource: tab.changeSource,
            workspacePath: ws,
            service: ref.watch(gitServiceProvider) ??
                const UnimplementedGitService(),
            onViewCode: () => ref
                .read(paneTabsProvider.notifier)
                .open(PaneTab.code(path, source: tab.changeSource)),
          );
        }
      case PaneTabKind.code:
        {
          final path = tab.path;
          if (path == null || path.isEmpty) {
            return _Stub(ScreensL10n.of(context).sidePaneNoWorkspace);
          }
          return CodePane(
            path: path,
            onOpenBlame: () => ref
                .read(paneTabsProvider.notifier)
                .open(PaneTab.blame(path)),
            onViewDiff: () => ref
                .read(paneTabsProvider.notifier)
                .open(PaneTab.diffFor(path, tab.changeSource)),
          );
        }
      case PaneTabKind.history:
        if (ws == null) {
          return _Stub(ScreensL10n.of(context).sidePaneNoWorkspace);
        }
        return HistoryPane(
          workspacePath: ws,
          service: ref.watch(gitServiceProvider) ??
              const UnimplementedGitService(),
        );
      case PaneTabKind.graph:
        if (ws == null) {
          return _Stub(ScreensL10n.of(context).sidePaneNoWorkspace);
        }
        return GraphPane(
          workspacePath: ws,
          service: ref.watch(gitServiceProvider) ??
              const UnimplementedGitService(),
        );
      case PaneTabKind.blame:
        final blamePath = tab.path;
        if (ws == null || blamePath == null) {
          return _Stub(ScreensL10n.of(context).sidePaneNoWorkspace);
        }
        final blameRpc = ref.watch(hostRpcProvider);
        return BlamePane(
          workspacePath: ws,
          path: blamePath,
          service: blameRpc == null
              ? const UnimplementedBlameService()
              : blameService(blameRpc),
        );
      case PaneTabKind.conflict:
        final path = tab.path;
        if (ws == null || path == null) {
          return _Stub(ScreensL10n.of(context).sidePaneNoWorkspace);
        }
        final rpc = ref.watch(hostRpcProvider);
        return ConflictPane(
          workspacePath: ws,
          path: path,
          service: rpc == null
              ? const UnimplementedConflictService()
              : conflictService(rpc),
          onResolved: () =>
              ref.read(paneTabsProvider.notifier).close(tab.id),
        );
      case PaneTabKind.selectionChat:
        return SessionScreen(sessionId: tab.sessionId ?? '', embedded: true);
      case PaneTabKind.subagent:
        // Reference SubagentSessionSidePane: the child session's own pane,
        // read-only (`readOnly` on its SessionPane). Our embedded
        // SessionScreen is that pane.
        return SessionScreen(
            sessionId: tab.sessionId ?? '', embedded: true, readOnly: true);
      case PaneTabKind.plan:
        return PlanDetailPane(
          sessionId: tab.sessionId ?? '',
          toolCallId: tab.toolCallId ?? '',
          initialMarkdown: tab.initialMarkdown,
        );
      case PaneTabKind.browser:
        return BrowserPane(
            initialUrl: tab.path == null || tab.path!.isEmpty ? null : tab.path);
      case PaneTabKind.subagentDirectory:
        // Reference SubagentDirectorySidePane: the children of this session,
        // live ones first and finished ones under them. A row opens the
        // child's pane through the same tab a subagent row opens.
        return SubagentDirectoryPane(
          parentSessionId: tab.sessionId ?? '',
          onOpenChild: (id) {
            final title = ref
                    .read(subagentRunsProvider)
                    .runs
                    .where((d) => d.sessionId == id)
                    .map((d) => d.name)
                    .firstOrNull ??
                id;
            ref.read(paneTabsProvider.notifier).open(PaneTab(
                'subagent.$id', PaneTabKind.subagent, title,
                sessionId: id));
          },
        );
      case PaneTabKind.plugin:
        return PluginPaneHost(
          scopeId: tab.id,
          title: tab.title,
          onClose: () =>
              ref.read(paneTabsProvider.notifier).close(tab.id),
        );
      case PaneTabKind.bashOutput:
        // Watched, not read. The registry notifies when a session appears, so
        // a tab restored before its session opened stops saying "unavailable"
        // as soon as the session opens. Absent now and absent forever are
        // different answers, and only the notification tells them apart - a
        // plain read would leave the pane lying for the life of the tab.
        return BashOutputPane(
          workId: tab.workId ?? '',
          state:
              ref.watch(sessionPaneRegistryProvider).of(tab.sessionId ?? ''),
          // The command's full output is a file on disk; the pane opens it in
          // a code tab the way the git pane opens a changed file.
          onOpenFullFile: (path) =>
              ref.read(paneTabsProvider.notifier).open(PaneTab.code(path)),
        );
      case PaneTabKind.other:
        return tab.title.isEmpty
            ? _NewTab(strings: strings, ar: ar, tabId: tab.id)
            : _Stub(ScreensL10n.of(context).sidePaneTabUnavailable);
    }
  }

  String? _workspacePath(WidgetRef ref) =>
      ref.watch(activeWorkspacePathProvider);
}

/// The files pane's row-menu handlers, keyed by the action the explorer can
/// emit. This map is the pane's whole list of destinations: [RowMenuAction]
/// cannot grow a value without files_row_actions_test.dart failing, which is
/// what stops a menu item being drawn with nowhere to go. The seven dead items
/// that accumulated before it were seven chances for exactly that.
@visibleForTesting
Map<RowMenuAction, Future<void> Function(TreeRow row)> filesRowActions({
  required Future<void> Function(String path, {required bool isDir}) onCreate,
  required Future<void> Function(TreeRow row) onRename,
  required Future<void> Function(TreeRow row) onDelete,
  required Future<void> Function(TreeRow row, {required bool absolute})
      onCopyPath,
}) =>
    {
      RowMenuAction.newFile: (r) => onCreate(r.path, isDir: false),
      RowMenuAction.newFolder: (r) => onCreate(r.path, isDir: true),
      RowMenuAction.rename: onRename,
      RowMenuAction.delete: onDelete,
      RowMenuAction.copyAbsolutePath: (r) => onCopyPath(r, absolute: true),
      RowMenuAction.copyRelativePath: (r) => onCopyPath(r, absolute: false),
    };

class _Files extends ConsumerStatefulWidget {
  const _Files({required this.strings, required this.workspacePath});
  final ExplorerStrings strings;
  final String? workspacePath;
  @override
  ConsumerState<_Files> createState() => _FilesState();
}

class _FilesState extends ConsumerState<_Files> {
  FileTreeController? _c;
  ViewerSource? _source;
  ViewerContent _content = const ViewerContent.loading();
  int _loadGen = 0;
  Uint8List? _imageBytes;
  bool _editing = false;
  TextEditingController? _editCtl;
  bool _saving = false;

  /// The read that filled the viewer. Its revision is what a save sends back;
  /// null means the read did not cover the whole file, so there is nothing to
  /// send and an edit must not be written.
  TextFileRead? _read;

  FilesOps? get _ops {
    final rpc = ref.read(hostRpcProvider);
    return rpc == null ? null : FilesOps(rpc);
  }

  Future<void> _run(Future<void> Function(FilesOps o) f) async {
    final o = _ops;
    if (o == null) return;
    try {
      await f(o);
      await _c?.refresh();
    } catch (e) {
      if (mounted) {
        await showFilesError(context, ref, e, onGranted: () => _c?.refresh());
      }
    }
  }

  Future<void> _create(String dir, {required bool isDir}) async {
    final l = widget.strings.edit!;
    final name = await askName(context,
        label: isDir ? l.newFolder : l.newFile, ok: l.save, cancel: l.cancel);
    if (name == null) return;
    await _run((o) => o.create(joinPath(dir, name), dir: isDir));
  }

  /// Dispatches a row-menu action through [filesRowActions], so the menu's
  /// items and this pane's handlers cannot drift apart: an action with no entry
  /// fails files_row_actions_test.dart rather than doing nothing quietly.
  Future<void> _onMenu(TreeRow row, RowMenuAction a) async {
    final h = filesRowActions(
      onCreate: _create,
      onRename: _renameRow,
      onDelete: _deleteRow,
      onCopyPath: _copyRowPath,
    )[a];
    // open and openInBrowser never arrive here: the tree performs them itself
    // before forwarding (treeHandledRowActions in the explorer package).
    await h?.call(row);
  }

  Future<void> _renameRow(TreeRow row) async {
    final l = widget.strings.edit!;
    final name = await askName(context,
        label: l.rename, initial: pathLeaf(row.path), ok: l.save, cancel: l.cancel);
    if (name == null || name == pathLeaf(row.path)) return;
    await _run((o) => o.rename(row.path, joinPath(parentOf(row.path), name)));
    if (_source?.path == row.path && mounted) setState(() => _source = null);
  }

  Future<void> _deleteRow(TreeRow row) async {
    final l = widget.strings.edit!;
    if (!await askConfirm(context,
        title: '${l.delete}: ${pathLeaf(row.path)}', ok: l.delete, cancel: l.cancel)) {
      return;
    }
    await _run((o) => o.delete(row.path));
    if (_source != null && _source!.path.startsWith(row.path) && mounted) {
      setState(() => _source = null);
    }
  }

  /// Copy absolute path / copy relative path. Row paths arrive from the host
  /// listing already absolute; the relative form is that path with the
  /// workspace root removed, not the row's display name, because a compacted
  /// chain draws several segments in one label.
  /// The workspace menu's "Copy path": the root of the tree on screen.
  Future<void> _copyWorkspacePath() async {
    final ws = widget.workspacePath;
    if (ws == null) return;
    await Clipboard.setData(ClipboardData(text: ws));
    if (!mounted) return;
    ReevToaster.show(context, message: context.r.startupGlobalCopied);
  }

  Future<void> _copyRowPath(TreeRow row, {required bool absolute}) async {
    var p = row.path;
    final ws = widget.workspacePath;
    if (!absolute && ws != null && p.startsWith(ws)) {
      p = p.substring(ws.length);
      while (p.startsWith('/')) {
        p = p.substring(1);
      }
    }
    await Clipboard.setData(ClipboardData(text: p));
    if (!mounted) return;
    ReevToaster.show(context, message: context.r.startupGlobalCopied);
  }

  void _startEdit() {
    _editCtl?.dispose();
    _editCtl = TextEditingController(text: _content.text);
    setState(() => _editing = true);
  }

  Future<void> _save() async {
    final src = _source;
    final o = _ops;
    final read = _read;
    if (src == null || o == null || _saving) return;
    if (read == null || read.revision == null) {
      // No revision: the loaded text is a partial read, so writing it back
      // would overwrite the rest of the file. Say so instead of writing.
      ReevToaster.show(context,
          message: context.r.codeViewerTooLargeToEdit('256 KiB'),
          kind: ReevToastKind.warning);
      return;
    }
    setState(() => _saving = true);
    final text = _editCtl?.text ?? '';
    try {
      await o.save(read, text);
      // The revision just used is spent. Re-read so the next save is a real
      // optimistic write too; if that read fails, no revision is kept and the
      // edit button goes away rather than offering a blind write.
      TextFileRead? after;
      try {
        after = await o.readTextFile(src.path, length: kTextReadMaxBytes);
      } catch (_) {
        after = null;
      }
      if (!mounted) return;
      setState(() {
        _read = after;
        _content = ViewerContent.ready(text);
        _editing = false;
      });
    } catch (e) {
      if (!mounted) return;
      if (RegExp(r'changed since|revision', caseSensitive: false).hasMatch('$e')) {
        ReevToaster.show(context,
            message: context.r.codeViewerEditConflict,
            kind: ReevToastKind.warning);
      } else {
        await showFilesError(context, ref, e, onGranted: () {});
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Widget _editor(BuildContext context) {
    final l = widget.strings.edit!;
    final c = context.colors;
    final t = context.typography;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Expanded(
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: TextField(
            controller: _editCtl,
            expands: true,
            maxLines: null,
            minLines: null,
            textAlignVertical: TextAlignVertical.top,
            keyboardType: TextInputType.multiline,
            style: t.sm.copyWith(color: c.foreground, fontFamily: 'monospace'),
            decoration: const InputDecoration(
                border: InputBorder.none, contentPadding: EdgeInsets.all(12)),
          ),
        ),
      ),
      Padding(
        padding: const EdgeInsets.all(8),
        child: Row(mainAxisAlignment: MainAxisAlignment.end, children: [
          TextButton(
              style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: _saving ? null : () => setState(() => _editing = false),
              child: Text(l.cancel)),
          const SizedBox(width: 8),
          FilledButton(
              style: FilledButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: _saving ? null : _save,
              child: Text(l.save)),
        ]),
      ),
    ]);
  }

  /// Load the selected file into the preview overlay (files lane:
  /// host/file/readTextFile {path, offset?, length?} -> {content, truncated,
  /// isBinary, ...}). Fetches up to 400 KiB; the 2000-line display cap is
  /// applied client-side. A "more" indicator for truncated files needs an
  /// explorer affordance (reported); binary files get the binary state.
  Future<void> _openViewer(ViewerSource src) async {
    // Video/audio files open the media preview dialog (media-preview channel)
    // instead of the text viewer, like the original PreviewPane.
    if (src.kind == ViewerKind.file &&
        await openMediaPreview(context, ref, src.path, src.title)) {
      return;
    }
    if (!mounted) return;
    setState(() {
      _source = src;
      _editing = false;
      _read = null;
      _content = const ViewerContent.loading();
    });
    final gen = ++_loadGen;
    _imageBytes = null;
    if (src.kind == ViewerKind.document) {
      // docx/pptx/xlsx: DocumentPreviewPane reads and renders by itself.
      setState(() => _content = const ViewerContent.ready(''));
      return;
    }
    if (src.kind == ViewerKind.image) {
      // Image: read the bytes and render them. A READ failure shows the
      // "can't read" state (and the grant flow for outside-root refusals); a
      // DECODE failure is shown by FileImagePreview as "preview unavailable".
      try {
        final bytes = await loadImageBytes(
            ref.read(fileImageLoaderProvider), src.path);
        if (gen != _loadGen || !mounted) return;
        setState(() {
          _imageBytes = bytes;
          _content = const ViewerContent.ready('');
        });
      } catch (e) {
        if (gen != _loadGen || !mounted) return;
        setState(() => _content = const ViewerContent.missing());
        if (needsFilesGrant(
            granted: ref.read(allFilesAccessProvider),
            outsideRoot: isOutsideRootError(e))) {
          showFilesError(context, ref, e, onGranted: () => _c?.refresh());
        }
      }
      return;
    }
    if (src.kind != ViewerKind.file) {
      setState(() => _content = const ViewerContent.imageUnavailable());
      return;
    }
    final ops = _ops;
    if (ops == null) {
      setState(() => _content = const ViewerContent.missing());
      return;
    }
    try {
      // 256 KiB is the hub's clamp; asking for more is silently cut to this.
      final res = await ops.readTextFile(src.path, length: kTextReadMaxBytes);
      if (gen != _loadGen || !mounted) return;
      if (res.isBinary) {
        setState(() => _content = const ViewerContent.binary());
        return;
      }
      var text = res.content;
      final lines = text.split('\n');
      // The 2000-line display cap makes the shown text a partial view too, so
      // it must count as truncated: editing what is shown would drop the rest.
      final linesCapped = lines.length > 2000;
      if (linesCapped) text = lines.take(2000).join('\n');
      setState(() {
        _read = res;
        _content =
            ViewerContent.ready(text, truncated: res.truncated || linesCapped);
      });
    } catch (e) {
      if (gen == _loadGen && mounted) {
        setState(() => _content = const ViewerContent.missing());
        if (needsFilesGrant(
            granted: ref.read(allFilesAccessProvider),
            outsideRoot: isOutsideRootError(e))) {
          showFilesError(context, ref, e, onGranted: () => _c?.refresh());
        }
      }
    }
  }

  Future<void> _openExternal(String path) async {
    final ok = await ReevRuntimeChannel().openExternal(path);
    if (!ok && mounted) {
      ReevToaster.show(context,
          message: widget.strings.viewerOpenExternalFailed,
          kind: ReevToastKind.warning);
    }
  }

  @override
  void initState() {
    super.initState();
    final src = ref.read(fileTreeSourceProvider);
    final ws = widget.workspacePath;
    if (src != null && ws != null) {
      _c = FileTreeController(workspacePath: ws, source: src)..init();
    }
    // A reveal that arrived before this tab was built (the git pane sets it and
    // then opens the tab) is picked up here, after the first frame, when the
    // tree has something to expand.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final pending = ref.read(fileTreeRevealProvider);
      if (pending != null) _reveal(pending);
    });
  }

  /// Opens the tree down to [path] and selects it, then clears the request.
  Future<void> _reveal(String path) async {
    final c = _c;
    if (c == null) return;
    ref.read(fileTreeRevealProvider.notifier).state = null;
    await c.revealFile(path);
  }

  @override
  void didUpdateWidget(_Files old) {
    super.didUpdateWidget(old);
    if (old.workspacePath == widget.workspacePath) return;
    // The active folder changed (picked in the composer): rebuild the tree.
    _c?.dispose();
    _c = null;
    _source = null;
    _editing = false;
    _loadGen++;
    final src = ref.read(fileTreeSourceProvider);
    final ws = widget.workspacePath;
    if (src != null && ws != null) {
      _c = FileTreeController(workspacePath: ws, source: src)..init();
    }
  }

  @override
  void dispose() {
    _c?.dispose();
    _editCtl?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // File-watcher push events refresh the tree + git overlay (debounced).
    ref.listen(workspaceFsTickProvider, (_, _) => _c?.refresh());
    // A reveal while this tab is already built: the tree is live, so it can be
    // opened down to the path straight away.
    ref.listen<String?>(fileTreeRevealProvider, (_, next) {
      if (next != null) _reveal(next);
    });
    final c = _c;
    if (c == null) {
      final sl = ScreensL10n.of(context);
      return _Empty(
          icon: Icons.folder_open,
          title: sl.sidePaneNoFiles,
          hint: sl.sidePaneNoFilesHint);
    }
    final canEdit = _source != null &&
        _source!.kind == ViewerKind.file &&
        _content.state == ViewerContentState.ready &&
        !_content.truncated &&
        _read?.revision != null;
    final l = widget.strings.edit;
    final pane = FileManagerPane(
        controller: c,
        strings: widget.strings,
        mobileOverlay: true,
        source: _source,
        content: _content,
        documentBuilder: _source?.kind == ViewerKind.document
            ? (ctx) {
                final rpc = ref.read(hostRpcProvider);
                if (rpc == null) {
                  return Center(child: Text(widget.strings.viewerMissing));
                }
                final host = docPreviewHostFor(rpc);
                final labels = docLabelsOf(ctx, ctx.r);
                final r = ctx.r;
                return DocumentPreviewPane(
                  key: ValueKey('doc:${_source!.path}'),
                  path: _source!.path,
                  host: host,
                  dark: Theme.of(ctx).brightness == Brightness.dark,
                  labels: labels,
                  // A PDF is rendered by Android's own PdfRenderer through
                  // reev/pdf; the host read above still runs, so the size cap
                  // applies to a PDF like any other document.
                  pdfBuilder: (_) => PdfRenderPreview(
                    key: ValueKey('pdf:${_source!.path}'),
                    path: _source!.path,
                    labels: PdfRenderLabels(
                      previousPage: r.codeViewerPdfPreviousPage,
                      nextPage: r.codeViewerPdfNextPage,
                      pageInput: r.codeViewerPdfPageInput,
                      zoomIn: r.codeViewerPdfZoomIn,
                      zoomOut: r.codeViewerPdfZoomOut,
                      // codeViewerPdfLoading, not the document preview's
                      // generic "Loading...": this pane is only ever a PDF.
                      loading: r.codeViewerPdfLoading,
                      // A file that fails says "Failed to load PDF" with the
                      // platform's reason under it. The old placeholder branch
                      // answered a PDF with a sentence that read like a missing
                      // feature; it is gone on purpose.
                      failed: r.codeViewerPdfLoadError,
                      noData: r.codeViewerPdfNoData,
                    ),
                  ),
                );
              }
            : null,
        onOpenExternal: _source != null &&
                (_source!.kind == ViewerKind.document ||
                    _source!.kind == ViewerKind.image ||
                    _content.state == ViewerContentState.binary)
            ? () => _openExternal(_source!.path)
            : null,
        imageBuilder: _imageBytes == null
            ? null
            : (_) => FileImagePreview(
                bytes: _imageBytes!,
                unavailableText: widget.strings.viewerImageUnavailable),
        onNavigate: _openViewer,
        onMenuAction: _onMenu,
        onCopyWorkspacePath: _copyWorkspacePath,
        onEdit: canEdit ? _startEdit : null,
        editorBuilder: _editing ? _editor : null,
        onCloseViewer: () => setState(() {
              _source = null;
              _editing = false;
              _loadGen++;
            }));
    if (l == null || _source != null) return pane;
    return Stack(children: [
      Positioned.fill(child: pane),
      PositionedDirectional(
        end: 16,
        bottom: 16,
        child: PopupMenuButton<bool>(
          tooltip: l.newFile,
          onSelected: (dir) => _create(widget.workspacePath!, isDir: dir),
          itemBuilder: (_) => [
            PopupMenuItem(value: false, child: Text(l.newFile)),
            PopupMenuItem(value: true, child: Text(l.newFolder)),
          ],
          child: Container(
            width: 48,
            height: 48,
            decoration: BoxDecoration(
                color: context.colors.foreground, shape: BoxShape.circle),
            child: Icon(Icons.add, color: context.colors.background),
          ),
        ),
      ),
    ]);
  }
}

/// "New tab" page: pick what to open (original new-tab). Renders the
/// reference launcher (packages/reev_session_pane new_tab_launcher.dart,
/// measured from the recording at t=162.25-166.5s), whose rows are the pane
/// kinds we can actually open here plus the "App plugins" section the
/// capture shows. The kind list, its capability filtering and every open
/// call are the ones this page already used; only the surface changed.
class _NewTab extends ConsumerWidget {
  const _NewTab({required this.strings, required this.ar, this.tabId});
  final ExplorerStrings strings;
  final bool ar;

  /// The tab this page IS, when it renders inside one. Null on the "no tab
  /// open" page, which has nothing to close.
  final String? tabId;

  /// Original SessionPane.handleOpenSelectionSideConversation: create the
  /// child session on the ACTIVE conversation's topic, then open its tab.
  Future<void> _openSelectionSideChat(BuildContext context, WidgetRef ref) async {
    final n = ref.read(paneTabsProvider.notifier);
    final sid = ref.read(activeSessionIdProvider);
    final t = ref.read(rs.conversationTransportProvider);
    if (sid == null || t is! rs.ReevWsConversationTransport) return;
    final title = context.r.sidePaneSelectionChat;
    try {
      final ack = await t.sendCommand(
        type: 'createSelectionSideSession',
        sessionId: sid,
        payload: const {},
        commandId: rs.newCommandId(),
      );
      final res = ack.result;
      final child = res is Map ? res['sessionId'] as String? : null;
      if ((!ack.isAdmitted && ack.status != 'noop') || child == null) {
        throw StateError('rejected');
      }
      n.open(PaneTab('selchat.$child', PaneTabKind.selectionChat, title,
          sessionId: child));
    } catch (e) {
      if (context.mounted) {
        ReevToaster.show(context,
            message: commandErrorText(context, e),
            kind: ReevToastKind.warning);
      }
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final n = ref.read(paneTabsProvider.notifier);
    final sideChatReady = ref.watch(activeSessionIdProvider) != null &&
        ref.watch(rs.conversationTransportProvider)
            is rs.ReevWsConversationTransport;
    final items = <(String, PaneTabKind, IconData, String, bool, void Function())>[
      ('files', PaneTabKind.files, Icons.folder_open, strings.fileManagerTitle, true,
          () => n.open(const PaneTab('files', PaneTabKind.files, ''))),
      ('review', PaneTabKind.review, Icons.difference_outlined, strings.tabReview, true,
          () => n.open(PaneTab('review', PaneTabKind.review, strings.tabReview))),
      ('terminal', PaneTabKind.terminal, Icons.terminal, context.r.terminalTitle, true,
          () => n.open(PaneTab('terminal', PaneTabKind.terminal, context.r.terminalTitle))),
      ('browser', PaneTabKind.browser, Icons.language, context.r.browserTitle, true,
          () => n.open(PaneTab('browser', PaneTabKind.browser, context.r.browserTitle))),
      // Side chat needs a live WS conversation; hidden (not disabled) when
      // the hub cannot create one.
      if (sideChatReady)
        ('selectionChat', PaneTabKind.selectionChat, Icons.chat_bubble_outline,
            context.r.sidePaneSelectionChat, true,
            () => _openSelectionSideChat(context, ref)),
      // Subagent directory needs a conversation to list children for; hidden
      // (not disabled) without one, like the side chat above.
      if (ref.watch(activeSessionIdProvider) != null)
        ('subagentdir', PaneTabKind.subagentDirectory, Icons.account_tree_outlined,
            context.r.sidePaneSubagentDirectory, true, () {
          final sid = ref.read(activeSessionIdProvider)!;
          n.open(PaneTab('subagentdir.$sid', PaneTabKind.subagentDirectory,
              context.r.sidePaneSubagentDirectory,
              sessionId: sid));
        }),
    ];
    // A row is offered only when its kind can render and its prerequisites hold. The kind filter
    // is paneKindsWithRealContent, not the per-row flag alone, so a row that would open the
    // unavailable stub cannot be added by flipping `enabled` to true.
    final offered = [
      for (final row in items)
        if (row.$5 && paneKindsWithRealContent.contains(row.$2)) row,
    ];
    final entries = [
      for (final (id, _, icon, label, _, _) in offered)
        pane.NewTabEntry(id: id, icon: icon, name: label, description: ''),
    ];
    // Built from offered, not items: the enabled gate lives in that filter now,
    // so building this from items re-opens the stub for disabled rows.
    final openById = {
      for (final (id, _, _, _, _, onTap) in offered) id: onTap,
    };
    return pane.NewTabLauncher(
      builtinTabs: entries,
      // No app-plugin catalog is wired to this pane yet; the launcher's own
      // empty state is the honest render until one is.
      plugins: const [],
      // The pane's own tab strip is the one chrome row: the launcher's top
      // bar would duplicate its close, add and expand buttons.
      showTopBar: false,
      // No session sits behind this page inside the pane, so it fills the
      // pane instead of leaving the recording's dimmed leading strip empty.
      fillWidth: true,
      onAddTab: () => n.add(),
      onClose: tabId == null ? null : () => n.close(tabId!),
      onOpenTab: (id) => openById[id]?.call(),
    );
  }
}

class _Stub extends StatelessWidget {
  const _Stub(this.text);
  final String text;
  @override
  Widget build(BuildContext context) => Center(
        child: Padding(
          padding: const EdgeInsets.all(24),
          child: Text(text,
              textAlign: TextAlign.center,
              style: context.typography.sm
                  .copyWith(color: context.colors.foregroundSubtle)),
        ),
      );
}

/// Icon + title + hint empty state (replaces a lone grey line).
class _Empty extends StatelessWidget {
  const _Empty({required this.icon, required this.title, required this.hint});
  final IconData icon;
  final String title, hint;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 32),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          Container(
            width: 48,
            height: 48,
            decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: colors.foreground.withValues(alpha: 0.06)),
            child: Icon(icon, size: 22, color: colors.foregroundSubtle),
          ),
          const SizedBox(height: 14),
          Text(title,
              textAlign: TextAlign.center,
              style: t.base.copyWith(
                  fontWeight: FontWeight.w600, color: colors.foreground)),
          const SizedBox(height: 4),
          Text(hint,
              textAlign: TextAlign.center,
              style: t.sm.copyWith(color: colors.foregroundSubtle)),
        ]),
      ),
    );
  }
}

/// Hides the strip's own 1px bottom border so the header row draws one line
/// across the strip and the buttons.

