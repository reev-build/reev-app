import 'package:reev_state/reev_state.dart'
    show Json, ResourceRepository, WorkspaceKey, savedWorkflowsRepositoryProvider;

import 'host_services.dart';

/// Saved workflows, read from the hub's `workflow` channel.
///
/// The method string is not a guess: `host/workflow/<command>` is how
/// `ServiceRegistry::dispatch` addresses a channel (reev-protocol/src/services/mod.rs:138-154),
/// `workflow` is the channel (reev-hub/src/lib.rs:214), and `saved` is the command the run host
/// answers (reev-android/src/workflow_host.rs:230). The same channel's `start {name, scope?,
/// args?, cwd?}` launches one.
///
/// The archive belongs to the engine, not the app: a workflow is written by the model's
/// `SaveWorkflow` tool, so this repository only lists. `create`/`update`/`delete` keep the base
/// class's `UnsupportedError` instead of pretending the app can write one.
class SavedWorkflowsHubRepository extends ResourceRepository<Json> {
  SavedWorkflowsHubRepository(this._rpc);

  final HostRpc? _rpc;

  /// One row per saved file, both archives, project first (the hub's order). `id` is
  /// `scope:name`, which is what the archive itself keys a workflow on: a project file and a
  /// global file may share a name, and the project one is the one that runs there.
  @override
  Future<List<Json>> list(WorkspaceKey key, String scope) async {
    final rpc = _rpc;
    if (rpc == null) return const [];
    final res = await rpc('host/workflow/saved', {'cwd': key.path});
    final rows = res is Map && res['workflows'] is List ? res['workflows'] as List : const [];
    return [
      for (final e in rows)
        if (e is Map)
          <String, dynamic>{
            'id': '${e['scope'] ?? 'project'}:${e['name'] ?? ''}',
            'name': '${e['name'] ?? ''}',
            'description': '${e['description'] ?? ''}',
            'whenToUse': e['whenToUse'],
            'args': e['args'],
            'scope': '${e['scope'] ?? 'project'}',
            'path': '${e['path'] ?? ''}',
          },
    ];
  }
}

/// Launches a saved workflow through the same channel. Returns the new run id, or throws the
/// host's own reason (`No saved workflow named 'x'`, a bad argument list, `session_busy`).
Future<String> startSavedWorkflow(
  HostRpc rpc, {
  required String cwd,
  required String name,
  String? scope,
  Map<String, Object?>? args,
}) async {
  final res = await rpc('host/workflow/start', {
    'cwd': cwd,
    'name': name,
    if (scope != null) 'scope': scope,
    if (args != null && args.isNotEmpty) 'args': args,
  });
  final runId = res is Map ? '${res['runId'] ?? ''}' : '';
  if (runId.isEmpty) throw StateError('the host did not return a run id');
  return runId;
}

/// The binding `savedWorkflowsProvider` has been missing: it was built on
/// `savedWorkflowsRepositoryProvider`, which is `_unset` (packages/reev_state/lib/src/resources/
/// workspace_resource.dart:129), so reading it could only throw `UnimplementedError`.
final savedWorkflowsHubOverride = savedWorkflowsRepositoryProvider.overrideWith(
    (ref) => SavedWorkflowsHubRepository(ref.watch(hostRpcProvider)));
