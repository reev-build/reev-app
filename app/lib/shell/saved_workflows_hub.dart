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
/// Both commands take an argument ARRAY, one options object as `params: [{...}]`, not the object
/// itself. The channel is registered through `FnChannel` (reev-hub/src/lib.rs:269-274), whose
/// decoder (reev-protocol/src/services_backend.rs:10-21) accepts `[]`, `null`, `{"args": [...]}`
/// or an empty object, and answers anything else with `proto.invalidPayload: params must be an
/// argument array` before the handler runs. The handler then reads its options from the first
/// element: `args.get("cwd")` (workflow_host.rs:396 `call`, :462 `cwd_of`). So this repository
/// takes [HostRpcArgs] (`t.callArgs`), the same binding the `usage` channel uses
/// (usage_hub.dart:36); the object payload of [HostRpc] belongs to the object services (`file`,
/// `git`, `terminal`, ...).
///
/// The archive belongs to the engine, not the app: a workflow is written by the model's
/// `SaveWorkflow` tool, so this repository only lists. `create`/`update`/`delete` keep the base
/// class's `UnsupportedError` instead of pretending the app can write one.
class SavedWorkflowsHubRepository extends ResourceRepository<Json> {
  SavedWorkflowsHubRepository(this._rpc);

  final HostRpcArgs? _rpc;

  /// One list holding both halves of the single `saved` reply: a row per saved file, both
  /// archives, project first (the hub's order), then the files the hub could not read, marked
  /// `invalid` and carrying the host's own reason.
  ///
  /// One read, both halves: `workflow/saved` returns `{workflows, invalid}` together, and a
  /// second read taken later could disagree with the first. Dropping `invalid` is not caution,
  /// it is a partial view of a reply we already hold.
  ///
  /// `id` is `scope:name`, which is what the archive itself keys a workflow on: a project file
  /// and a global file may share a name, and the project one is the one that runs there.
  @override
  Future<List<Json>> list(WorkspaceKey key, String scope) async {
    final rpc = _rpc;
    // A missing transport is not an empty archive. `savedWorkflowsProvider` renders whatever this
    // returns, and `[]` would tell the user "you have no saved workflows" when the truth is that
    // nothing has been asked yet (tests and fixtures have no WS transport: host_services.dart:9).
    if (rpc == null) throw StateError('host/workflow/saved: no transport');
    final res = await rpc('host/workflow/saved', [
      {'cwd': key.path}
    ]);
    if (res is! Map) {
      throw StateError('host/workflow/saved: reply is not an object: $res');
    }
    final rows = res['workflows'] is List ? res['workflows'] as List : const [];
    final invalid = res['invalid'] is List ? res['invalid'] as List : const [];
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
      for (final e in invalid)
        if (e is Map)
          <String, dynamic>{
            'id': 'invalid:${e['path'] ?? ''}',
            'name': '',
            'description': '',
            'scope': '',
            'path': '${e['path'] ?? ''}',
            // The code the host put beside the prose (workflow_support.rs CODE_PARSE_ERROR /
            // CODE_READ_ERROR): the pane picks its own sentence from it, so the reason reads in the
            // app's language. The prose still travels, for logs and as the fallback when a code has
            // no sentence here yet.
            'code': e['code'] is String ? e['code'] as String : null,
            'reason': '${e['reason'] ?? ''}',
            'invalid': true,
          },
    ];
  }
}

/// What the host answered a launch with: the run id, and its own words about the start.
///
/// The message travels because the host sends it (`workflow_host.rs:448` `{runId, message}`) and
/// it is the only thing there is to show: `start` returns no session id, so run-then-switch-to-
/// the-new-run (what the reference does) cannot be expressed from here yet.
typedef SavedWorkflowLaunch = ({String runId, String message});

/// Launches a saved workflow through the same channel. Returns the host's run id and message, or
/// throws the host's own reason (`No saved workflow named 'x'`, a bad argument list,
/// `session_busy`).
Future<SavedWorkflowLaunch> startSavedWorkflow(
  HostRpcArgs rpc, {
  required String cwd,
  required String name,
  String? scope,
  Map<String, Object?>? args,
}) async {
  final res = await rpc('host/workflow/start', [
    {
      'cwd': cwd,
      'name': name,
      if (scope != null && scope.isNotEmpty) 'scope': scope,
      if (args != null && args.isNotEmpty) 'args': args,
    }
  ]);
  final m = res is Map ? res : const {};
  final runId = '${m['runId'] ?? ''}';
  if (runId.isEmpty) throw StateError('the host did not return a run id');
  return (runId: runId, message: '${m['message'] ?? ''}');
}

/// The binding `savedWorkflowsProvider` has been missing: it was built on
/// `savedWorkflowsRepositoryProvider`, which is `_unset` (packages/reev_state/lib/src/resources/
/// workspace_resource.dart:129), so reading it could only throw `UnimplementedError`.
final savedWorkflowsHubOverride = savedWorkflowsRepositoryProvider.overrideWith(
    (ref) => SavedWorkflowsHubRepository(ref.watch(hostRpcArgsProvider)));
