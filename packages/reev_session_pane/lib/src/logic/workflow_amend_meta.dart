// The settings-change meta for the run an `AmendWorkflow` call launched.
//
// Source of truth is the call's own input: it is the record that the user
// changed a setting, and it names the predecessor it amends. The "from" side
// is not in the payload - an amend sends only what changed - so it comes from
// the predecessor run in the same projection, which is the only honest place
// it exists.
//
// A field the call did not set is left out rather than filled from the
// predecessor: from == to would draw "subagents on X" for a run whose model
// never changed. An explicit null in the payload means "session model" / "the
// default limit", which this row cannot express yet, so it is left out too -
// unpopulated beats half-filled.
import 'workflow_graph.dart';
import 'workflow_settings_change.dart';

WorkflowSettingsAmendMeta? amendMetaFromToolInput(
  Map<Object?, Object?> input, {
  WorkflowRun? newRun,
  WorkflowRun? predecessor,
}) {
  final model = input['subagentModel'];
  final limit = input['maxConcurrency'];
  final modelSet = model is String;
  final limitSet = limit is num;
  if (!modelSet && !limitSet) return null;
  return WorkflowSettingsAmendMeta(
    predecessorRunId:
        input['runId'] is String ? input['runId'] as String : null,
    subagentModelFrom: modelSet ? predecessor?.subagentModel : null,
    subagentModelTo: modelSet ? model : null,
    maxConcurrencyFrom: limitSet ? predecessor?.concurrencyLimit : null,
    maxConcurrencyTo: limitSet ? limit.toInt() : null,
    ceiling: newRun?.concurrencyCeiling,
  );
}
