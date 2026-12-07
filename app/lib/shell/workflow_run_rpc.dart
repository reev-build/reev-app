import 'host_services.dart';

/// The run-lifecycle half of the hub's `workflow` channel: `resume`.
///
/// The channel is registered through `FnChannel` (reev-hub/src/lib.rs:269-274), so `params` is a
/// positional argument array and the handler reads its options from the first element -
/// `run_id` from `args.get("runId")` in the `resume` arm
/// (reev-android/src/workflow_host.rs:407-410), called from `call` at :396. An object
/// payload is refused by the decoder (reev-protocol/src/services_backend.rs:10-21) with
/// `proto.invalidPayload: params must be an argument array` before the handler is reached, which
/// is what a Resume tap used to get.
///
/// The host answers its own refusal - already live, already settled, no journal for the id, a
/// changed script - so the caller has something to show. The digest's row drops this future
/// (reev_session_pane/lib/src/widgets/row_view.dart:487), so a refusal that nobody catches is
/// also a refusal nobody sees; that is unchanged here.
Future<Object?> resumeWorkflowRun(HostRpcArgs rpc, String runId) =>
    rpc('host/workflow/resume', [{'runId': runId}]);
