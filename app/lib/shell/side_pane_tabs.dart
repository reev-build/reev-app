import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import '../screens/git_screen.dart';
import '../screens/session_screen.dart';
import 'browser_pane.dart';
import 'plugins/plugin_pane_host.dart';
import 'plan_pane.dart';
import 'package:reev_state/reev_state.dart' as rs;
import 'app_state.dart';
import 'host_services.dart';
import 'media_preview_host.dart';
import 'hub_error_text.dart';
import 'host_watcher.dart';
import 'terminal_view.dart';
import 'services.dart';
import 'side_pane_drawer.dart';
import '../l10n/app_localization.dart';
import 'slots.dart';

/// Kinds of tab the app can host in the side pane today. The original also
/// has browser, browser-permissions, treemapping, whiteboard, model
/// trajectory, plugin market, developer tools, web view, browser-use,
/// bash output, subagent, selection chat, plan detail, plugin UI and
/// workflow tabs: those open a labelled placeholder until their tracks land.
enum PaneTabKind { files, review, terminal, diff, browser, plan, selectionChat, plugin, other }

class PaneTab {
  const PaneTab(this.id, this.kind, this.title,
      {this.path, this.sessionId, this.toolCallId, this.initialMarkdown});
  final String id;
  final PaneTabKind kind;
  final String title;
  final String? path;

  /// Plan-detail tabs: the owning conversation and its plan tool call
  /// (original PlanDetailSidePaneTab). [initialMarkdown] is the fallback
  /// shown until the live snapshot resolves.
  final String? sessionId;
  final String? toolCallId;
  final String? initialMarkdown;

  SidePaneTab toStrip() => SidePaneTab(
        id: id,
        type: switch (kind) {
          PaneTabKind.files => SidePaneTabType.fileManager,
          PaneTabKind.review => SidePaneTabType.git,
          PaneTabKind.diff => SidePaneTabType.diff,
          _ => SidePaneTabType.other,
        },
        title: title,
        icon: switch (kind) {
          PaneTabKind.terminal => Icons.terminal,
          PaneTabKind.browser => Icons.language,
          _ => null,
        },
        sourcePath: path,
      );
}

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

  void add() => open(PaneTab('new-${DateTime.now().microsecondsSinceEpoch}',
      PaneTabKind.other, ''));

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
  final id = ref.watch(activeWorkspaceIdProvider);
  if (id == null) return null;
  return ref
      .watch(workspaceEntriesProvider)
      .where((w) => w.workspaceKey == id)
      .firstOrNull
      ?.workspacePath;
});

/// File-tree backend over host/file/readdir + host/git; null (empty state)
/// until a WS transport and an active workspace both exist.
final fileTreeSourceProvider = Provider<FileTreeDataSource?>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  final ws = ref.watch(activeWorkspacePathProvider);
  if (rpc == null || ws == null) return null;
  return RpcFileTreeSource(rpc, ws);
});

/// Git backend over host/git/*; null until a WS transport is connected.
final gitServiceProvider = Provider<RpcGitService?>((ref) {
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
    final strings = ar ? ExplorerStrings.ar : ExplorerStrings.en;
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
            ? _Stub(ar ? 'لا توجد مساحة عمل نشطة' : 'No active workspace')
            : GitScreen(
                workspacePath: ws,
                service: ref.watch(gitServiceProvider) ??
                    const UnimplementedGitService(),
              );
      case PaneTabKind.terminal:
        if (slots.terminal != null) return slots.terminal!(context);
        return ws == null
            ? _Stub(ar ? 'لا توجد مساحة عمل نشطة' : 'No active workspace')
            : TerminalView(workspacePath: ws);
      case PaneTabKind.diff:
        return slots.diff?.call(context, tab.path ?? '') ??
            _Stub(tab.path ?? '');
      case PaneTabKind.selectionChat:
        return SessionScreen(sessionId: tab.sessionId ?? '', embedded: true);
      case PaneTabKind.plan:
        return PlanDetailPane(
          sessionId: tab.sessionId ?? '',
          toolCallId: tab.toolCallId ?? '',
          initialMarkdown: tab.initialMarkdown,
        );
      case PaneTabKind.browser:
        return BrowserPane(
            initialUrl: tab.path == null || tab.path!.isEmpty ? null : tab.path);
      case PaneTabKind.plugin:
        return PluginPaneHost(
          scopeId: tab.id,
          title: tab.title,
          onClose: () =>
              ref.read(paneTabsProvider.notifier).close(tab.id),
        );
      case PaneTabKind.other:
        return tab.title.isEmpty
            ? _NewTab(strings: strings, ar: ar)
            : _Stub(ar ? 'هذا النوع من التبويبات غير متاح بعد' : 'This tab type is not available yet');
    }
  }

  String? _workspacePath(WidgetRef ref) =>
      ref.watch(activeWorkspacePathProvider);
}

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
      _content = const ViewerContent.loading();
    });
    if (src.kind != ViewerKind.file) {
      setState(() => _content = const ViewerContent.imageUnavailable());
      return;
    }
    final gen = ++_loadGen;
    final rpc = ref.read(hostRpcProvider);
    if (rpc == null) {
      setState(() => _content = const ViewerContent.missing());
      return;
    }
    try {
      final res = await rpc('host/file/readTextFile', {
        'path': src.path,
        'length': 400 * 1024,
      });
      if (gen != _loadGen || !mounted) return;
      if (res is Map && res['isBinary'] == true) {
        setState(() => _content = const ViewerContent.binary());
        return;
      }
      var text = res is Map ? '${res['content'] ?? ''}' : '';
      final truncated = res is Map && res['truncated'] == true;
      final lines = text.split('\n');
      if (lines.length > 2000) text = lines.take(2000).join('\n');
      setState(() => _content = ViewerContent.ready(text, truncated: truncated));
    } catch (_) {
      if (gen == _loadGen && mounted) {
        setState(() => _content = const ViewerContent.missing());
      }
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
  }

  @override
  void dispose() {
    _c?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // File-watcher push events refresh the tree + git overlay (debounced).
    ref.listen(workspaceFsTickProvider, (_, _) => _c?.refresh());
    final c = _c;
    if (c == null) {
      final ar = Localizations.localeOf(context).languageCode == 'ar';
      return _Empty(
          icon: Icons.folder_open,
          title: ar ? 'لا توجد ملفات للعرض' : 'No files to show',
          hint: ar
              ? 'ستظهر ملفات مساحة العمل هنا عند الاتصال'
              : 'Workspace files appear here once connected');
    }
    return FileManagerPane(
        controller: c,
        strings: widget.strings,
        mobileOverlay: true,
        source: _source,
        content: _content,
        onNavigate: _openViewer,
        onCloseViewer: () => setState(() {
              _source = null;
              _loadGen++;
            }));
  }
}

/// "New tab" page: pick what to open (original new-tab).
class _NewTab extends ConsumerWidget {
  const _NewTab({required this.strings, required this.ar});
  final ExplorerStrings strings;
  final bool ar;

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
            message: hubErrorText(context, e,
                fallback: context.r.cmdNotSupportedYet),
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
    final items = [
      (Icons.folder_open, strings.fileManagerTitle, true,
          () => n.open(const PaneTab('files', PaneTabKind.files, ''))),
      (Icons.difference_outlined, strings.tabReview, true,
          () => n.open(PaneTab('review', PaneTabKind.review, strings.tabReview))),
      (Icons.terminal, ar ? 'الطرفية' : 'Terminal', true,
          () => n.open(PaneTab('terminal', PaneTabKind.terminal, ar ? 'الطرفية' : 'Terminal'))),
      (Icons.language, context.r.sidePaneWebViewTitle, true,
          () => n.open(PaneTab('browser', PaneTabKind.browser, context.r.sidePaneWebViewTitle))),
      (Icons.chat_bubble_outline, context.r.sidePaneSelectionChat, sideChatReady,
          () => _openSelectionSideChat(context, ref)),
    ];
    final colors = context.colors;
    final t = context.typography;
    return ListView(padding: const EdgeInsets.all(12), children: [
      for (final (icon, label, enabled, onTap) in items)
        Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: Opacity(
            opacity: enabled ? 1 : 0.5,
            child: Material(
              color: colors.foreground.withValues(alpha: 0.05),
              borderRadius: BorderRadius.circular(12),
              child: InkWell(
                borderRadius: BorderRadius.circular(12),
                onTap: enabled ? onTap : null,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 48),
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                        horizontal: 12, vertical: 8),
                    child: Row(children: [
                      Icon(icon, size: 18, color: colors.foregroundSubtle),
                      const SizedBox(width: 12),
                      Expanded(
                          child: Text(label,
                              style: t.base
                                  .copyWith(color: colors.foreground))),
                    ]),
                  ),
                ),
              ),
            ),
          ),
        ),
    ]);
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

