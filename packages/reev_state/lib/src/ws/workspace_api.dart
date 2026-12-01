import 'workspaces_feed.dart';
import 'ws_conversation_transport.dart';

/// One entry of `reev/workspace/list`.
class WorkspaceEntry {
  const WorkspaceEntry(
      {required this.workspacePath, this.workspaceIdentity, required this.label, required this.kind, this.connectionState});

  factory WorkspaceEntry.fromJson(Map<String, dynamic> j) => WorkspaceEntry(
        workspacePath: j['workspacePath'] as String,
        workspaceIdentity: j['workspaceIdentity'] as String?,
        label: (j['label'] as String?) ?? (j['workspacePath'] as String),
        kind: (j['kind'] as String?) ?? 'local',
        connectionState: j['connectionState'] as String?,
      );

  final String workspacePath;
  final String? workspaceIdentity;
  final String label;
  final String kind; // local | remote
  final String? connectionState;

  /// Same derivation as [WorkspaceFact]: `workspaceIdentity.trim() || workspacePath`.
  String get workspaceKey => WorkspaceFact(workspacePath: workspacePath, workspaceIdentity: workspaceIdentity).workspaceKey;
  String? get authority => WorkspaceFact(workspacePath: workspacePath, workspaceIdentity: workspaceIdentity).authority;
  String get host => authority ?? 'local';
}

class WorkspaceList {
  const WorkspaceList(this.workspaces, {this.activeWorkspaceKey});
  final List<WorkspaceEntry> workspaces;
  final String? activeWorkspaceKey;
}

class ProjectRoot {
  const ProjectRoot(this.rootPath, this.position, this.isPrimary);
  final String rootPath;
  final int position;
  final bool isPrimary;
}

class ProjectEntry {
  const ProjectEntry({required this.id, required this.hostId, required this.name, required this.roots, required this.pinned});

  factory ProjectEntry.fromJson(Map<String, dynamic> j) => ProjectEntry(
        id: j['id'] as String,
        hostId: j['hostId'] as String,
        name: j['name'] as String,
        pinned: (j['pinned'] as bool?) ?? false,
        roots: [
          for (final r in (j['roots'] as List? ?? const []))
            ProjectRoot((r as Map)['rootPath'] as String, ((r['position'] as num?) ?? 0).toInt(), (r['isPrimary'] as bool?) ?? false)
        ],
      );

  final String id;
  final String hostId;
  final String name;
  final List<ProjectRoot> roots;
  final bool pinned;
}

/// REEV-only list RPCs on the Rust hub (next to `reev/workspace/searchFiles`).
/// `reev/workspace/list` -> `{workspaces:[{workspacePath, workspaceIdentity?, label, kind, connectionState?}], activeWorkspaceKey?}`
/// `reev/project/list`   -> `{projects:[{id, hostId, name, roots:[{rootPath,position,isPrimary}], pinned}]}`
class ReevWorkspaceApi {
  ReevWorkspaceApi(this.transport);
  final ReevWsConversationTransport transport;

  Future<WorkspaceList> listWorkspaces() async {
    await transport.client.ensureConnected();
    final res = await transport.call('reev/workspace/list', {}) as Map;
    return WorkspaceList(
      [for (final w in (res['workspaces'] as List? ?? const [])) WorkspaceEntry.fromJson((w as Map).cast<String, dynamic>())],
      activeWorkspaceKey: res['activeWorkspaceKey'] as String?,
    );
  }

  Future<List<ProjectEntry>> listProjects() async {
    await transport.client.ensureConnected();
    final res = await transport.call('reev/project/list', {}) as Map;
    return [for (final p in (res['projects'] as List? ?? const [])) ProjectEntry.fromJson((p as Map).cast<String, dynamic>())];
  }
}
