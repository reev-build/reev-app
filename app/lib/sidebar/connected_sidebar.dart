import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import '../l10n/app_localization.dart';

import '../router.dart';
import '../screens/active_composer_base.dart';
import '../shell/app_state.dart';
import '../shell/host_services.dart' show hostRpcProvider;
import '../shell/markdown_context.dart' show notifyToast;
import '../shell/side_pane_tabs.dart'
    show PaneTab, PaneTabKind, paneTabsProvider;
import '../shell/services.dart';
import 'sidebar.dart';
import 'sidebar_sort.dart';
import 'sidebar_view.dart';
import 'task_context_menu.dart';
import 'task_search_sheet.dart';

/// Sidebar bound to the sessions index of the active workspace and the router.
class ConnectedSidebar extends ConsumerWidget {
  const ConnectedSidebar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final base = ref.watch(activeComposerBaseProvider);
    final ov = ref.watch(sessionFlagOverridesProvider);
    final chrome = ref.read(chromeProvider.notifier);
    final loc0 = GoRouterState.of(context).uri.path;
    final sel0 = loc0.startsWith('/session/') ? loc0.substring(9) : null;
    final nowMs = DateTime.now().millisecondsSinceEpoch;
    var tasks = const <SidebarTask>[];
    var loading = false;
    // An index in error leaves the list empty with nothing to explain it, so
    // the sidebar says so and offers Retry instead of looking like "no tasks".
    var indexError = false;
    final indexKeys = <WorkspaceKey>[];
    // Session -> the workspace root it runs in, for the menu's copy-path item.
    final taskWorkspacePath = <String, String>{};
    var groups = const <SidebarProject>[];
    final workspaces = ref.watch(workspaceEntriesProvider);
    final projects = ref.watch(projectEntriesProvider);
    final view = ref.watch(sidebarViewProvider);
    final sort = ref.watch(sidebarSortProvider);
    final groupedView = view == SidebarView.projects &&
        (projects.isNotEmpty || workspaces.length > 1);
    if (groupedView) {
      final byKey = <String, List<SidebarTask>>{};
      for (final w in workspaces) {
        final k = WorkspaceKey(w.workspacePath,
            identity: w.workspaceIdentity ?? '', authority: w.host);
        final idx = ref.watch(sessionsIndexProvider(k));
        indexKeys.add(k);
        loading = loading || idx.status == SessionsIndexStatus.connecting;
        indexError = indexError || idx.status == SessionsIndexStatus.error;
        byKey[w.workspaceKey] = [
          ..._pinnedFirst(
              sidebarTasksFromSummaries(idx.ordered, ov, context,
                  nowMs: nowMs,
                  sort: sort,
                  onSnooze: (sid, id) => sendSnoozeAutoResolution(ref, sid, id),
                  manualOrder: ref.watch(manualOrderProvider(w.workspaceKey)),
                  remoteUnavailable:
                      remoteUnavailableOf(w.workspaceIdentity, w.connectionState)),
              sel0),
        ];
      }
      for (final e in byKey.entries) {
        final w = workspaces.where((x) => x.workspaceKey == e.key).firstOrNull;
        if (w == null) continue;
        for (final t in e.value) {
          taskWorkspacePath[t.id] = w.workspacePath;
        }
      }
      groups = groupSidebarProjects(projects, workspaces,
          (k) => [for (final s in byKey[k] ?? const <SidebarTask>[]) s]);
      groups = [
        for (final p in groups)
          SidebarProject(
              id: p.id,
              name: p.name,
              tasks: p.tasks,
              pinned: p.pinned,
              hostTag: p.id.startsWith('ws:')
                  ? workspaces
                      .where((w) => 'ws:${w.workspaceKey}' == p.id)
                      .firstOrNull
                      ?.host
                  : null),
      ];
    } else {
      // Recently-updated view: one flat list from the active workspace, or the
      // first known workspace when there is no active composer yet.
      final flat = base?.workspace ??
          (workspaces.isEmpty
              ? null
              : WorkspaceKey(workspaces.first.workspacePath,
                  identity: workspaces.first.workspaceIdentity ?? '',
                  authority: workspaces.first.host));
      if (flat != null) {
        final entry = workspaces
            .where((w) =>
                w.workspacePath == flat.path &&
                (w.workspaceIdentity ?? '') == flat.identity)
            .firstOrNull;
        final idx = ref.watch(sessionsIndexProvider(flat));
        indexKeys.add(flat);
        loading = idx.status == SessionsIndexStatus.connecting;
        indexError = idx.status == SessionsIndexStatus.error;
        // No connection state for a workspace the hub has not listed yet: the
        // badge stays off rather than guessing one.
        tasks = _pinnedFirst(
            sidebarTasksFromSummaries(idx.ordered, ov, context,
                nowMs: nowMs,
                sort: sort,
                onSnooze: (sid, id) => sendSnoozeAutoResolution(ref, sid, id),
                manualOrder:
                    ref.watch(manualOrderProvider(workspaceKeyOf(flat))),
                remoteUnavailable: remoteUnavailableOf(
                    entry?.workspaceIdentity ?? flat.identity, entry?.connectionState)),
            sel0);
        for (final t in tasks) {
          taskWorkspacePath[t.id] = flat.path;
        }
      }
    }
    final loc = GoRouterState.of(context).uri.path;
    final selected = loc.startsWith('/session/') ? loc.substring(9) : null;
    // Reading a session is what marks it read (reference: selecting a task
    // hands its unreadAt to the engine, which clears the marker). The flag
    // drops locally at once and the clear goes out as setSessionUnread -
    // `expectedUnreadAt` is what stops it clearing a marker someone else set
    // after this row was drawn.
    if (selected != null) _clearUnreadOnOpen(ref, selected);
    _reconcileUnread(ref, indexKeys);
    void go(String l) {
      chrome.closeOverlays();
      context.go(l);
    }

    return ReevSidebar(
      tasks: tasks,
      projects: groups,
      loading: loading,
      indexError: indexError,
      onRetry: indexKeys.isEmpty
          ? null
          : () {
              for (final k in indexKeys) {
                ref.read(sessionsIndexProvider(k).notifier).connect();
              }
            },
      selectedId: selected,
      onNewTask: () => go(Routes.home),
      onNewTaskInProject: groups.isEmpty
          ? null
          : (pid) {
              final w = workspaceForProject(pid, projects, workspaces);
              if (w != null) {
                ref.read(activeWorkspaceIdProvider.notifier).state = w.workspaceKey;
                ref.read(activeComposerBaseProvider.notifier).state = (
                  workspace: WorkspaceKey(w.workspacePath,
                      identity: w.workspaceIdentity ?? '', authority: w.host),
                  scope: ComposerScope('mobile', w.host, pid.startsWith('ws:') ? null : pid),
                );
              }
              go(Routes.home);
            },
      // Automations and the marketplace are settings sections.
      // Close the overlay first (it otherwise stays over the pushed route, so the row looked dead).
      onAutomations: () {
        chrome.closeOverlays();
        context.push(Routes.automations);
      },
      onMarketplace: () {
        chrome.closeOverlays();
        context.push(Routes.marketplace);
      },
      onArchives: () => context.push(Routes.settingsArchives),
      onOpenTask: (id) => go(Routes.session(id)),
      // Close the sidebar first: it slides OVER the pushed route otherwise
      // (emulator finding: gear looked like it showed the sessions sidebar).
      onSettings: () {
        ref.read(chromeProvider.notifier).closeOverlays();
        context.push(Routes.settings);
      },
      onViewMenu: () => showSidebarViewSheet(
            context: context,
            current: view,
            sort: sort,
            onPick: (v) => setSidebarView(ref, v),
            onSort: (v) => setSidebarSort(ref, v),
          ),
      // Reordering is the manual order, so it exists only while the manual
      // order is the one on screen: dragging under "Created" would rewrite a
      // sequence the list is not showing. The drop takes the drawn order of
      // that group, moves the row, and writes the result through
      // nextManualOrder, which is the only thing that writes the sequence.
      onReorderTask: sort == SidebarSort.manual
          ? (String group, List<String> drawn, String moved, String target) {
              final path = taskWorkspacePath[moved];
              final w =
                  workspaces.where((x) => x.workspacePath == path).firstOrNull;
              if (w == null) return;
              final next =
                  reorderVisible(visible: drawn, moved: moved, target: target);
              if (identical(next, drawn)) return;
              setManualOrder(
                  ref,
                  w.workspaceKey,
                  nextManualOrder(
                      visible: next,
                      stored: manualOrderFor(ref, w.workspaceKey)));
            }
          : null,
      reorderHandleLabel: context.r.taskGroupReorder,
      onSearch: () => showTaskSearchSheet(
            context: context,
            projects: groups,
            looseTasks: tasks,
            // Full-text search rides the hub `search` channel; read lazily so
            // a transport that connects later still answers.
            rpc: () => ref.read(hostRpcProvider),
            onOpenTask: (id) => go(Routes.session(id)),
          ),
      onTaskAction: (id) {
        final all = [for (final p in groups) ...p.tasks, ...tasks];
        final t = all.where((x) => x.id == id).firstOrNull;
        showTaskActionsSheet(
          context: context,
          taskId: id,
          title: t?.title ?? '',
          onRename: (newTitle) => renameSession(ref, id, newTitle),
          onDelete: () async {
            await deleteSession(ref, id);
            // The session we were reading is gone; leaving the pane on it
            // would keep a dead chat on screen with no row to return to.
            if (selected == id && context.mounted) go(Routes.home);
          },
          pinned: t?.pinned ?? false,
          onPin: (v) => setSessionFlag(ref, id, 'setSessionPinned', 'pinned', v),
          onArchive: () => setSessionFlag(ref, id, 'setSessionArchived', 'archived', true),
          onMarkUnread: () => markSessionUnread(ref, id),
          onModelTrajectory: () => openModelTrajectory(ref, context, id),
          // Row 105's two live entries. The header's ellipsis opens this same
          // sheet, so both entry points gain them together.
          onOpenInFileManager: taskWorkspacePath[id] == null
              ? null
              : () {
                  ref
                      .read(paneTabsProvider.notifier)
                      .open(const PaneTab('files', PaneTabKind.files, ''));
                  ref.read(chromeProvider.notifier).openSidePane();
                },
          onGoToConfig: () => go(Routes.settingsModels),
          workspacePath: taskWorkspacePath[id],
          taskFilePath: t?.sessionFilePath,
          logFilePath: t?.eventLogPath,
        );
      },
    );
  }
}

/// Drops a mark-unread override the index has had its chance to confirm.
///
/// Runs once per build while any override is pending. The window is
/// [unreadEvidenceSnapshots]: the hub re-syncs the index after an admitted
/// command, so the marker can arrive a frame or two after the ack, and a
/// snapshot in between must not be read as a refusal. Past the window the index
/// has spoken, so the dot goes rather than staying up on our word alone.
void _reconcileUnread(WidgetRef ref, List<WorkspaceKey> keys) {
  if (ref.read(unreadEvidenceProvider).isEmpty) return;
  Future.microtask(() {
    final markers = <String, int?>{};
    for (final k in keys) {
      for (final s in ref.read(sessionsIndexProvider(k)).ordered) {
        markers['${s['sessionId']}'] = (s['unreadAt'] as num?)?.toInt();
      }
    }
    final (o, w) = unreadAfterEvidence(
        ref.read(sessionFlagOverridesProvider),
        ref.read(unreadEvidenceProvider),
        markers);
    ref.read(sessionFlagOverridesProvider.notifier).state = o;
    ref.read(unreadEvidenceProvider.notifier).state = w;
  });
}

/// Flags the hub acknowledged but the index summary has not shown yet
/// (sessionId -> {pinned|archived|deleted: value}); keeps menus and lists
/// truthful right after an action. `deleted` is set only after the hub admits
/// the delete: nothing here removes a row optimistically, so a refused delete
/// leaves the row exactly where it was.
final sessionFlagOverridesProvider =
    StateProvider<Map<String, Map<String, bool>>>((_) => const {});

Map<String, dynamic> withFlagOverrides(
    Map<String, Map<String, bool>> o, Map<String, dynamic> s) {
  final f = o['${s['sessionId']}'];
  return f == null ? s : {...s, ...f};
}

/// Archived sessions are hidden from the list; pinned ones come first
/// (stable within each group, newest activity first as ordered).
List<SidebarTask> _pinnedFirst(List<SidebarTask> all, String? selected) {
  // Empty prewarmed drafts (no title, idle) are not tasks yet: hide them
  // unless the user has one open.
  bool emptyDraft(SidebarTask t) =>
      t.title.isEmpty && !t.running && t.statusColor == null && t.id != selected;
  final live = [
    for (final t in all)
      if (!t.archived && !emptyDraft(t)) t,
  ];
  return [...live.where((t) => t.pinned), ...live.where((t) => !t.pinned)];
}

/// setSessionPinned / setSessionArchived (hub session commands; BE-confirmed
/// names). The index delta then flips the flag on the summary.
Future<void> setSessionFlag(
    WidgetRef ref, String sessionId, String type, String key, bool value) async {
  final t = ref.read(conversationTransportProvider);
  if (t is! ReevWsConversationTransport) {
    throw StateError('$type requires the WS transport');
  }
  final ack = await t.sendCommand(
    type: type,
    sessionId: sessionId,
    payload: {'sessionId': sessionId, key: value},
    commandId: newCommandId(),
  );
  if (!ack.isAdmitted && ack.status != 'noop') {
    throw StateError('$type ${ack.status} ${ack.reasonCode ?? ''}');
  }
  final cur = ref.read(sessionFlagOverridesProvider);
  ref.read(sessionFlagOverridesProvider.notifier).state = {
    ...cur,
    sessionId: {...?cur[sessionId], key: value},
  };
}

/// Archived sessions across the known workspaces (Settings > Archives).
final archivedSessionsProvider = Provider<List<ArchivedSessionRow>>((ref) {
  final workspaces = ref.watch(workspaceEntriesProvider);
  final base = ref.watch(activeComposerBaseProvider);
  final keys = [
    for (final w in workspaces)
      WorkspaceKey(w.workspacePath,
          identity: w.workspaceIdentity ?? '', authority: w.host),
    if (workspaces.isEmpty && base != null) base.workspace,
  ];
  final out = <ArchivedSessionRow>[];
  final ov = ref.watch(sessionFlagOverridesProvider);
  for (final k in keys) {
    for (final s0 in ref.watch(sessionsIndexProvider(k)).ordered) {
      final s = withFlagOverrides(ov, s0);
      if (s['archived'] != true || s['deleted'] == true) continue;
      out.add(ArchivedSessionRow('${s['sessionId']}', sanitizeSessionTitle('${s['title'] ?? ''}'),
          (s['lastActivityAt'] as num?)?.toInt()));
    }
  }
  return out;
});

class ArchivedSessionRow {
  const ArchivedSessionRow(this.id, this.title, this.lastActivityAt);
  final String id, title;
  final int? lastActivityAt;
}

/// How many of the session's model calls the sheet asks for.
///
/// The read is session-scoped on purpose: the reference's row is "View model trajectory" on a
/// task, so the door means the session, not one turn. It still needs a bound - the host keeps up
/// to 200 records per turn and rolls the file at 8 MB, and this sheet is a plain list with no
/// virtualization - so the engine is asked for the newest [trajectoryCallLimit] calls and sets
/// `truncated` when it had to drop older ones, which the sheet draws as "showing the most recent
/// calls".
const trajectoryCallLimit = 200;

/// The model trajectory sheet: the session's model calls, read from the engine's own record
/// (`session/trajectory`) and mapped onto the sheet's model. A failed read toasts; an empty answer
/// opens the sheet anyway, because "0 calls" is the truth.
Future<void> openModelTrajectory(
    WidgetRef ref, BuildContext context, String sessionId) async {
  final r = context.r;
  try {
    final api = ref.read(zcodeSessionApiProvider);
    if (api == null) throw StateError('model trajectory requires the WS session api');
    final answer =
        await api.readModelTrajectory(sessionId, limit: trajectoryCallLimit);
    final records = trajectoryRecordsFromJson({'records': answer.records});
    if (!context.mounted) return;
    await ModelTrajectorySheet.show(context,
        records: records, truncated: answer.truncated);
  } catch (_) {
    if (context.mounted) notifyToast(r.cmdNotSupportedYet);
  }
}

/// renameSession is not a CAS command (merged-18 command.rs). A rejected ack
/// throws so the dialog can show the failure toast.
Future<void> renameSession(WidgetRef ref, String sessionId, String title) async {
  final t = ref.read(conversationTransportProvider);
  if (t is! ReevWsConversationTransport) {
    throw StateError('rename requires the WS transport');
  }
  final ack = await t.sendCommand(
    type: 'renameSession',
    sessionId: sessionId,
    payload: {'title': title},
    commandId: newCommandId(),
  );
  if (!ack.isAdmitted && ack.status != 'noop') {
    throw StateError('renameSession ${ack.status} ${ack.reasonCode ?? ''}');
  }
}

Future<void> deleteSession(WidgetRef ref, String sessionId) async {
  final t = ref.read(conversationTransportProvider);
  if (t is! ReevWsConversationTransport) {
    throw StateError('delete requires the WS transport');
  }
  final ack = await t.sendCommand(
    type: 'deleteSession',
    sessionId: sessionId,
    payload: const {},
    commandId: newCommandId(),
  );
  if (!ack.isAdmitted && ack.status != 'noop') {
    throw StateError('deleteSession ${ack.status} ${ack.reasonCode ?? ''}');
  }
  // Admitted. The hub closes the session (engine closeSession) and we have no
  // index push we can count on, so record the deletion ourselves, the way pin
  // and archive do. Without this the row stays in the list forever.
  final cur = ref.read(sessionFlagOverridesProvider);
  ref.read(sessionFlagOverridesProvider.notifier).state = {
    ...cur,
    sessionId: {...?cur[sessionId], 'deleted': true},
  };
}

/// Sidebar rows for one workspace: hub summaries with the acknowledged-flag
/// overrides (pin/archive/deleted/unread) folded in.
List<SidebarTask> sidebarTasksFromSummaries(
  Iterable<Map<String, dynamic>> summaries,
  Map<String, Map<String, bool>> overrides,
  BuildContext context, {
  int? nowMs,
  bool remoteUnavailable = false,
  SidebarSort sort = SidebarSort.manual,
  List<String> manualOrder = const [],
  SnoozeSender? onSnooze,
}) =>
    sortSidebarTasks(
        [
          for (final s in summaries)
            taskOf(withFlagOverrides(overrides, s), context,
                nowMs: nowMs, remoteUnavailable: remoteUnavailable, onSnooze: onSnooze),
        ],
        sort,
        manualOrder: manualOrder);

/// The prefs key a workspace's stored order lives under: the hub's own
/// workspaceId rule (identity when it has one, else the path), so the grouped
/// view and the flat view write the same sequence.
String workspaceKeyOf(WorkspaceKey k) {
  final i = k.identity.trim();
  return i.isEmpty ? k.path : i;
}

/// The hub reports a connection state per workspace; anything other than
/// "online" (today it only ever sends "online") means a remote workspace whose
/// rows cannot be reached - the reference's disconnected/reconnecting overlay.
bool remoteUnavailableOf(String? identity, String? connectionState) =>
    (identity ?? '').trim().startsWith('remote:') &&
    connectionState != null &&
    connectionState != 'online';

/// Unread is the hub's marker (`unreadAt` on the summary) or the local
/// mark-unread override, whichever the index has most recently supported: the
/// override is dropped the moment the index answers (see
/// [unreadAfterEvidence]), so a dot can never outlive the evidence for it.
bool taskUnread(Map<String, dynamic> s) => s['unread'] == true || s['unreadAt'] != null;

/// The payload for the mark-unread command. One command with a bool, mirroring
/// the reference's single setTaskUnread with two kinds
/// (useWorkspaceTaskNavigation.ts:158-195): mark-unread sets a marker,
/// mark-read clears it only if it still equals [expectedUnreadAt], the value
/// the row rendered. A null expected value clears unconditionally, which is
/// what a client that never saw a marker has to send.
Map<String, dynamic> sessionUnreadPayload(String sessionId,
        {required bool unread, int? expectedUnreadAt}) =>
    {
      'sessionId': sessionId,
      'unread': unread,
      if (!unread && expectedUnreadAt != null) 'expectedUnreadAt': expectedUnreadAt,
    };

/// How many index snapshots a mark-unread override may survive before it is
/// dropped. Two: the hub re-syncs the index after an admitted command
/// (reev-protocol/src/hub.rs:1306), and that sync can land a frame later than
/// the ack. Past that window the index has spoken and it did not agree, so the
/// override goes rather than keeping a dot the server never confirmed.
const int unreadEvidenceSnapshots = 2;

/// One index snapshot's worth of reconciliation. Returns the override map and
/// the remaining-window map after this snapshot:
/// - a session whose summary now carries its own marker has evidence: the
///   override goes, agree or disagree;
/// - otherwise the window ticks down, and at zero the override goes anyway.
(Map<String, Map<String, bool>>, Map<String, int>) unreadAfterEvidence(
  Map<String, Map<String, bool>> overrides,
  Map<String, int> window,
  Map<String, int?> summaryUnreadAt,
) {
  if (window.isEmpty) return (overrides, window);
  var o = overrides;
  final w = <String, int>{};
  for (final e in window.entries) {
    final id = e.key;
    final marker = summaryUnreadAt[id];
    final left = e.value - 1;
    if (marker != null || left <= 0) {
      o = withUnread(o, id, unread: false);
    } else {
      w[id] = left;
    }
  }
  return (o, w);
}

/// Marks a session unread in the sidebar.
///
/// The row's dot appears immediately and the command goes out behind it. The
/// hub half (`setSessionUnread`) is a pending backend change: until it lands,
/// an older hub refuses the command and the override is rolled back, so the
/// row returns to the truth instead of showing a flag nothing persisted.
void markSessionUnread(WidgetRef ref, String sessionId) {
  final cur = ref.read(sessionFlagOverridesProvider);
  ref.read(sessionFlagOverridesProvider.notifier).state =
      withUnread(cur, sessionId, unread: true);
  ref.read(unreadEvidenceProvider.notifier).state = {
    ...ref.read(unreadEvidenceProvider),
    sessionId: unreadEvidenceSnapshots,
  };
  unawaited(sendSessionUnread(ref, sessionId, unread: true).then((ok) {
    if (!ok) dropUnreadOverride(ref, sessionId);
  }).catchError((_) => dropUnreadOverride(ref, sessionId)));
}

/// Who stops a prompt's countdown: the session it belongs to and the prompt's id.
typedef SnoozeSender = Future<bool> Function(String sessionId, String interactionId);

/// The badge's tap: stop one question's auto-answer countdown
/// (`snoozeInteractionAutoResolution`, engine_executor.rs:726).
///
/// True only when the engine says it paused this question. A refusal arrives as
/// an ack with `fault.session.interactionNotSnoozable` and `snoozed: false`, so
/// a row that treats every admitted ack as a snooze would tell the user it
/// stopped a countdown that is still running.
Future<bool> sendSnoozeAutoResolution(
    WidgetRef ref, String sessionId, String interactionId) async {
  final t = ref.read(conversationTransportProvider);
  if (t is! ReevWsConversationTransport) return false;
  final outcome = await ReevInteractionCommands(t)
      .snoozeInteractionAutoResolution(sessionId, interactionId);
  return outcome.snoozed;
}

/// Sends the command. True when the hub admitted it (or answered noop, which
/// is the same outcome for a marker that was already where we wanted it).
Future<bool> sendSessionUnread(WidgetRef ref, String sessionId,
    {required bool unread, int? expectedUnreadAt}) async {
  final t = ref.read(conversationTransportProvider);
  if (t is! ReevWsConversationTransport) return false;
  final ack = await t.sendCommand(
    type: 'setSessionUnread',
    sessionId: sessionId,
    payload: sessionUnreadPayload(sessionId,
        unread: unread, expectedUnreadAt: expectedUnreadAt),
    commandId: newCommandId(),
  );
  return ack.isAdmitted || ack.status == 'noop';
}

void dropUnreadOverride(WidgetRef ref, String sessionId) {
  ref.read(sessionFlagOverridesProvider.notifier).state =
      withUnread(ref.read(sessionFlagOverridesProvider), sessionId, unread: false);
  final w = {...ref.read(unreadEvidenceProvider)}..remove(sessionId);
  ref.read(unreadEvidenceProvider.notifier).state = w;
}

/// Sessions whose mark-unread override is still waiting for the index to show
/// it; the value is the snapshots left before the override is dropped.
final unreadEvidenceProvider =
    StateProvider<Map<String, int>>((_) => const <String, int>{});

/// One place for the unread flag's effect on the override map: [unread] true
/// adds it, false drops it (and the session's entry when nothing else is
/// left, so a stale entry cannot outlive the flag it carried).
Map<String, Map<String, bool>> withUnread(
    Map<String, Map<String, bool>> cur, String sessionId, {required bool unread}) {
  final f = cur[sessionId];
  if (unread) {
    return {
      ...cur,
      sessionId: {...?f, 'unread': true},
    };
  }
  if (f == null || f['unread'] != true) return cur;
  final next = {...f}..remove('unread');
  return {
    for (final e in cur.entries)
      if (e.key != sessionId) e.key: e.value,
    if (next.isNotEmpty) sessionId: next,
  };
}

/// Opening a session clears its local unread flag. Deferred one microtask
/// because the caller runs during build.
void _clearUnreadOnOpen(WidgetRef ref, String sessionId) {
  final f = ref.read(sessionFlagOverridesProvider)[sessionId];
  if (f == null || f['unread'] != true) return;
  Future.microtask(() async {
    // Reading a session is what marks it read, locally and on the wire: the
    // reference hands the marker the row rendered to the engine, which clears
    // it only if it still matches (useWorkspaceTaskNavigation.ts:158-195).
    dropUnreadOverride(ref, sessionId);
    await sendSessionUnread(ref, sessionId, unread: false).catchError((_) => false);
  });
}

SidebarTask taskOf(Map<String, dynamic> s, BuildContext context,
    {int? nowMs, bool remoteUnavailable = false, SnoozeSender? onSnooze}) {
  // The engine reports an unanswered Allow/Deny prompt as waiting_permission on
  // state.updated and flips it back on the same wire line when the answer lands
  // (backend/crates/reev-agent-core/src/wire.rs:900-906). Read it as its own
  // state: before this, the row fell through to "no state" and a session that
  // was blocked on the user looked stopped.
  final status = s['status'];
  final running = status == 'running';
  // The hub reports a blocked prompt twice: the status string covers a tool
  // Allow/Deny, and the index summary carries the interaction head for both
  // kinds (backend/crates/reev-index/src/types.rs:87-94: interactionId, kind,
  // toolName, autoResolution). Read both, or a session blocked on a model
  // question stays unmarked because the engine has no status for it.
  final pending = s['pendingInteraction'];
  final pendingMap = pending is Map ? pending : null;
  final pendingKind = '${pendingMap?['kind'] ?? ''}';
  final auto = pendingMap?['autoResolution'];
  final autoMap = auto is Map ? auto : null;
  // snoozed means the countdown is stopped on purpose: no ring, but still a
  // prompt waiting on the user (reference TaskInteractionBadge.tsx:56-58).
  final countdown = autoMap != null && '${autoMap['state']}' != 'snoozed';
  // The badge's tap needs the prompt itself, not just its window: the id it
  // sends, the toolName that makes it an Ask, and the state that says it is
  // already snoozed (reevInteractionBadgePresentation).
  final autoState = autoMap == null ? null : '${autoMap['state']}';
  final pendingId = pendingMap?['interactionId'];
  final pendingTool = pendingMap?['toolName'];
  final sessionId = '${s['sessionId']}';
  final waiting = status == 'waiting_permission' || pendingMap != null;
  final interactionKind = pendingKind == 'userInput'
      ? ReevInteractionKind.userInput
      : ReevInteractionKind.permission;
  return SidebarTask(
    id: '${s['sessionId']}',
    title: sanitizeSessionTitle('${s['title'] ?? ''}'),
    running: running,
    waiting: waiting,
    interactionKind: interactionKind,
    interactionId: pendingId is String && pendingId.isNotEmpty ? pendingId : null,
    interactionToolName: pendingTool is String ? pendingTool : null,
    autoResolutionState: autoState,
    countdownVisibleAtMs:
        countdown ? (autoMap['visibleAt'] as num?)?.toInt() : null,
    countdownDeadlineAtMs:
        countdown ? (autoMap['deadlineAt'] as num?)?.toInt() : null,
    // The catalog already carried the reference's own words for this
    // (taskList.stopCountdown); until now nothing called them.
    snoozeLabel: context.r.taskListStopCountdown,
    onSnoozeCountdown: onSnooze == null ? null : (id) => onSnooze(sessionId, id),
    sessionFilePath: s['sessionFilePath'] as String?,
    eventLogPath: s['eventLogPath'] as String?,
    pinned: s['pinned'] == true,
    // A deleted session is hidden the same way an archived one is; the list
    // is the only reader of this flag.
    archived: s['archived'] == true || s['deleted'] == true,
    unread: taskUnread(s),
    // The flat row draws its error dot from this flag, not from statusColor:
    // without it a failed turn showed nothing at all there (the grouped row
    // only got a red dot because it reads the colour). The status is the one
    // source, so this is read from it and not latched anywhere.
    error: s['status'] == 'error',
    added: (s['changeSummary']?['added'] as num?)?.toInt() ?? 0,
    removed: (s['changeSummary']?['removed'] as num?)?.toInt() ?? 0,
    remoteUnavailable: remoteUnavailable,
    // The index summary carries `unreadAt` once the backend sets a marker.
    time: relativeTaskTime(
        (s['lastActivityAt'] as num?)?.toInt(), context,
        nowMs: nowMs),
    statusColor: running
        ? context.colors.brand
        : status == 'error'
            ? context.colors.destructive
            // The grouped list and the search sheet draw this color as a dot;
            // amber is the attention token, so the same session reads the same
            // way in both lists.
            : waiting
                ? context.colors.warning
                : null,
    createdAtMs: (s['createdAt'] as num?)?.toInt(),
    updatedAtMs: (s['lastActivityAt'] as num?)?.toInt(),
  );
}

/// Original formatTaskRelativeTime: now / {m}m / {h}h / {d}d from the
/// session's lastActivityAt epoch millis. Null when the stamp is missing.
String? relativeTaskTime(int? lastActivityAt, BuildContext context,
    {int? nowMs}) {
  if (lastActivityAt == null || lastActivityAt <= 0) return null;
  final now = nowMs ?? DateTime.now().millisecondsSinceEpoch;
  final r = context.r;
  final minutes = ((now - lastActivityAt) / 60000).floor();
  if (minutes < 1) return r.taskListJustNow;
  if (minutes < 60) return r.taskListMinutesAgo(minutes);
  final hours = (minutes / 60).floor();
  if (hours < 24) return r.taskListHoursAgo('$hours');
  return r.taskListDaysAgo((hours / 24).floor());
}

/// Groups tasks by project: a workspace belongs to the project that lists its
/// path as a root. Workspaces in no project become their own group (named by
/// the hub label). Pinned projects come first, then hub order.
List<SidebarProject> groupSidebarProjects(
  List<ProjectEntry> projects,
  List<WorkspaceEntry> workspaces,
  List<SidebarTask> Function(String workspaceKey) tasksFor,
) {
  final claimed = <String>{};
  final out = <SidebarProject>[];
  for (final p in projects) {
    final roots = {for (final r in p.roots) r.rootPath};
    final tasks = <SidebarTask>[];
    for (final w in workspaces) {
      if (roots.contains(w.workspacePath)) {
        claimed.add(w.workspaceKey);
        tasks.addAll(tasksFor(w.workspaceKey));
      }
    }
    out.add(SidebarProject(id: p.id, name: p.name, tasks: tasks, pinned: p.pinned));
  }
  for (final w in workspaces) {
    if (claimed.contains(w.workspaceKey)) continue;
    out.add(SidebarProject(id: 'ws:${w.workspaceKey}', name: w.label, tasks: tasksFor(w.workspaceKey)));
  }
  final pinned = out.where((p) => p.pinned).toList();
  return [...pinned, ...out.where((p) => !p.pinned)];
}

/// The workspace a "new task in project" should target: the first workspace
/// under one of the project's roots. Workspace-only groups use their own key.
WorkspaceEntry? workspaceForProject(
    String projectId, List<ProjectEntry> projects, List<WorkspaceEntry> workspaces) {
  if (projectId.startsWith('ws:')) {
    final k = projectId.substring(3);
    for (final w in workspaces) {
      if (w.workspaceKey == k) return w;
    }
    return null;
  }
  for (final p in projects) {
    if (p.id != projectId) continue;
    final roots = {for (final r in p.roots) r.rootPath};
    for (final w in workspaces) {
      if (roots.contains(w.workspacePath)) return w;
    }
  }
  return null;
}
