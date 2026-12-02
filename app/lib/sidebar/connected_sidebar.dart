import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

import '../router.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import '../shell/app_state.dart';
import '../shell/services.dart';
import 'sidebar.dart';
import 'task_context_menu.dart';
import 'task_search_sheet.dart';

/// Sidebar bound to the sessions index of the active workspace and the router.
class ConnectedSidebar extends ConsumerWidget {
  const ConnectedSidebar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final base = ref.watch(activeComposerBaseProvider);
    final chrome = ref.read(chromeProvider.notifier);
    final nowMs = DateTime.now().millisecondsSinceEpoch;
    var tasks = const <SidebarTask>[];
    var loading = false;
    var groups = const <SidebarProject>[];
    final workspaces = ref.watch(workspaceEntriesProvider);
    final projects = ref.watch(projectEntriesProvider);
    if (projects.isNotEmpty || workspaces.length > 1) {
      final byKey = <String, List<SidebarTask>>{};
      for (final w in workspaces) {
        final idx = ref.watch(sessionsIndexProvider(WorkspaceKey(w.workspacePath,
            identity: w.workspaceIdentity ?? '', authority: w.host)));
        loading = loading || idx.status == SessionsIndexStatus.connecting;
        byKey[w.workspaceKey] = [
          for (final s in idx.ordered) taskOf(s, context, nowMs: nowMs),
        ];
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
    } else if (base != null) {
      final idx = ref.watch(sessionsIndexProvider(base.workspace));
      loading = idx.status == SessionsIndexStatus.connecting;
      tasks = [for (final s in idx.ordered) taskOf(s, context, nowMs: nowMs)];
    }
    final loc = GoRouterState.of(context).uri.path;
    final selected = loc.startsWith('/session/') ? loc.substring(9) : null;
    void go(String l) {
      chrome.closeOverlays();
      context.go(l);
    }

    return ReevSidebar(
      tasks: tasks,
      projects: groups,
      loading: loading,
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
      // Close the overlay first (it otherwise stays over the pushed route,
      // so the row looked dead) and deep-link the section.
      onAutomations: () {
        chrome.closeOverlays();
        context.push(Routes.settingsAutomations);
      },
      onMarketplace: () {
        chrome.closeOverlays();
        context.push(Routes.settingsPlugins);
      },
      onOpenTask: (id) => go(Routes.session(id)),
      // Close the sidebar first: it slides OVER the pushed route otherwise
      // (emulator finding: gear looked like it showed the sessions sidebar).
      onSettings: () {
        ref.read(chromeProvider.notifier).closeOverlays();
        context.push(Routes.settings);
      },
      onSearch: () => showTaskSearchSheet(
            context: context,
            projects: groups,
            looseTasks: tasks,
            onOpenTask: (id) => go(Routes.session(id)),
          ),
      onTaskAction: (id) {
        final all = [for (final p in groups) ...p.tasks, ...tasks];
        final t = all.where((x) => x.id == id).firstOrNull;
        showTaskActionsSheet(
          context: context,
          taskId: id,
          title: t?.title ?? '',
          onRename: (newTitle) => _renameSession(ref, id, newTitle),
          onDelete: () => _deleteSession(ref, id),
        );
      },
    );
  }
}

/// renameSession is not a CAS command (merged-18 command.rs). A rejected ack
/// throws so the dialog can show the failure toast.
Future<void> _renameSession(WidgetRef ref, String sessionId, String title) async {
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

Future<void> _deleteSession(WidgetRef ref, String sessionId) async {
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
}

SidebarTask taskOf(Map<String, dynamic> s, BuildContext context,
    {int? nowMs}) {
  final running = s['status'] == 'running';
  return SidebarTask(
    id: '${s['sessionId']}',
    title: '${s['title'] ?? ''}',
    running: running,
    time: relativeTaskTime(
        (s['lastActivityAt'] as num?)?.toInt(), context,
        nowMs: nowMs),
    statusColor: running
        ? context.colors.brand
        : s['status'] == 'error'
            ? context.colors.destructive
            : null,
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
