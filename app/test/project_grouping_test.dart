import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  final ws = [
    const WorkspaceEntry(workspacePath: '/w/a', label: 'a', kind: 'local'),
    const WorkspaceEntry(workspacePath: '/w/b', workspaceIdentity: 'remote:ssh:dev:/w/b', label: 'b', kind: 'local'),
    const WorkspaceEntry(workspacePath: '/w/c', label: 'c', kind: 'local'),
  ];
  final projects = [
    ProjectEntry.fromJson({
      'id': 'p1',
      'hostId': 'local',
      'name': 'Alpha',
      'pinned': false,
      'roots': [
        {'rootPath': '/w/a', 'position': 0, 'isPrimary': true},
        {'rootPath': '/w/b', 'position': 1, 'isPrimary': false},
      ],
    }),
    ProjectEntry.fromJson({'id': 'p2', 'hostId': 'local', 'name': 'Pinned', 'pinned': true, 'roots': []}),
  ];
  List<SidebarTask> tasksFor(String k) => [SidebarTask(id: 't-$k', title: k)];

  test('workspaces group under the project that lists their path', () {
    final g = groupSidebarProjects(projects, ws, tasksFor);
    expect(g.map((p) => p.id), ['p2', 'p1', 'ws:/w/c'], reason: 'pinned first, then hub order, then unassigned');
    final alpha = g.firstWhere((p) => p.id == 'p1');
    expect(alpha.tasks.map((t) => t.id), ['t-/w/a', 't-remote:ssh:dev:/w/b']);
    expect(g.firstWhere((p) => p.id == 'p2').tasks, isEmpty);
    expect(g.last.name, 'c');
  });

  test('new task in project targets the first workspace under its roots', () {
    expect(workspaceForProject('p1', projects, ws)!.workspacePath, '/w/a');
    expect(workspaceForProject('ws:/w/c', projects, ws)!.workspacePath, '/w/c');
    expect(workspaceForProject('p2', projects, ws), isNull);
    expect(workspaceForProject('nope', projects, ws), isNull);
  });
}
