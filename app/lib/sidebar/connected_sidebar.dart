import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter/widgets.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_state/reev_state.dart';

import '../router.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;
import '../shell/app_state.dart';
import '../shell/services.dart';
import 'sidebar.dart';

/// Sidebar bound to the sessions index of the active workspace and the router.
class ConnectedSidebar extends ConsumerWidget {
  const ConnectedSidebar({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final base = ref.watch(activeComposerBaseProvider);
    final chrome = ref.read(chromeProvider.notifier);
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
          for (final s in idx.ordered) taskOf(s),
        ];
      }
      groups = groupSidebarProjects(projects, workspaces, (k) => byKey[k] ?? const []);
    } else if (base != null) {
      final idx = ref.watch(sessionsIndexProvider(base.workspace));
      loading = idx.status == SessionsIndexStatus.connecting;
      tasks = [for (final s in idx.ordered) taskOf(s)];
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
      onAutomations: () => context.push(Routes.settings),
      onMarketplace: () => context.push(Routes.settings),
      onOpenTask: (id) => go(Routes.session(id)),
      onSettings: () => context.push(Routes.settings),
    );
  }
}

SidebarTask taskOf(Map<String, dynamic> s) => SidebarTask(
      id: '${s['sessionId']}',
      title: '${s['title'] ?? ''}',
      running: s['status'] == 'running',
    );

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
