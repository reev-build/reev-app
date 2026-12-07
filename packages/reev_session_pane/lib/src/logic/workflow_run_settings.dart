// Port of workflow-timeline/workflowRunSettings.ts: pure rules of the settings
// popover. Which runs are configurable, where the form starts, what Apply
// sends, what a rejected ACK says. Pure, no store.
import 'model_picker_codec.dart';
import 'workflow_graph.dart';

/// Session model (the "session model" entry takes its name from it): the
/// persisted sparse selection first, else the UI-effective provider/model.
({String providerId, String modelId})? workflowSessionModelOf({
  ({String providerId, String modelId})? modelSelection,
  required String provider,
  required String model,
}) {
  if (modelSelection != null) return modelSelection;
  final providerId = provider.trim();
  final modelId = model.trim();
  return providerId.isNotEmpty && modelId.isNotEmpty
      ? (providerId: providerId, modelId: modelId)
      : null;
}

/// Subagent model in the form: the session model, or one concrete model (maybe
/// with a thinking level).
sealed class WorkflowRunSettingsModel {
  const WorkflowRunSettingsModel();
}

class SessionSettingsModel extends WorkflowRunSettingsModel {
  const SessionSettingsModel();
  @override
  bool operator ==(Object other) => other is SessionSettingsModel;
  @override
  int get hashCode => 1;
}

class ConcreteSettingsModel extends WorkflowRunSettingsModel {
  const ConcreteSettingsModel(
      {required this.providerId, required this.modelId, this.level});
  final String providerId;
  final String modelId;
  final String? level;
  @override
  bool operator ==(Object other) =>
      other is ConcreteSettingsModel &&
      other.providerId == providerId &&
      other.modelId == modelId &&
      other.level == level;
  @override
  int get hashCode => Object.hash(providerId, modelId, level);
}

/// The form's two settings. `bound == null` means "this run has no bound of its
/// own" (runs on the default concurrency).
class WorkflowRunSettingsDraft {
  const WorkflowRunSettingsDraft({required this.model, required this.bound});
  final WorkflowRunSettingsModel model;
  final int? bound;

  WorkflowRunSettingsDraft copyWith(
          {WorkflowRunSettingsModel? model, int? Function()? bound}) =>
      WorkflowRunSettingsDraft(
          model: model ?? this.model,
          bound: bound == null ? this.bound : bound());
}

/// The part of the payload Apply sends (workId is added by the host). Three
/// states per field like the tool: omitted = keep; null = reset.
class WorkflowRunSettingsChange {
  const WorkflowRunSettingsChange({
    this.hasSubagentModel = false,
    this.subagentModel,
    this.hasMaxConcurrency = false,
    this.maxConcurrency,
  });

  /// Whether the `subagentModel` key is present (null value = back to session).
  final bool hasSubagentModel;
  final String? subagentModel;

  /// Whether the `maxConcurrency` key is present (null value = drop own bound).
  final bool hasMaxConcurrency;
  final int? maxConcurrency;

  int get keyCount => (hasSubagentModel ? 1 : 0) + (hasMaxConcurrency ? 1 : 0);
}

/// Which runs can be configured. pending/running yes; stopped yes unless it was
/// superseded by an amendment (its successor is live); errored yes (retry with
/// another model is the common fix); completed no (every ask replays from
/// cache); a run not in the projection has no settings to show.
bool isWorkflowRunConfigurable(WorkflowRun? run) {
  if (run == null) return false;
  switch (run.status) {
    case RunStatus.pending:
    case RunStatus.running:
    case RunStatus.errored:
      return true;
    case RunStatus.stopped:
      return run.supersededBy == null && run.stopReason != 'superseded';
    case RunStatus.completed:
      return false;
  }
}

/// Default concurrency D: only `run.concurrencyCeiling` (always sent at start).
/// It is a start point, not a cap. Better to say "unknown" than pass a learned
/// cap off as the default.
int? workflowRunDefaultConcurrency(WorkflowRun run) => run.concurrencyCeiling;

/// Canonical string -> form model. An unparseable string is kept as a concrete
/// model that cannot be found (treating it as session model would be wrong).
WorkflowRunSettingsModel workflowRunSettingsModelOf(String? canonical) {
  final text = canonical?.trim();
  if (text == null || text.isEmpty) return const SessionSettingsModel();
  try {
    final parsed = parseModelPickerValue(text);
    return ConcreteSettingsModel(
        providerId: parsed.providerId,
        modelId: parsed.modelId,
        level: parsed.reasoningLevel);
  } on FormatException {
    return ConcreteSettingsModel(providerId: '', modelId: text);
  }
}

/// Form model -> canonical `providerId/modelId[$level]`; session has none.
String? workflowRunSettingsModelCanonical(WorkflowRunSettingsModel model) {
  switch (model) {
    case SessionSettingsModel():
      return null;
    case ConcreteSettingsModel():
      if (model.providerId.isEmpty) return model.modelId;
      return formatModelPickerValue(ParsedModelPicker(
          providerId: model.providerId,
          modelId: model.modelId,
          reasoningLevel: model.level));
  }
}

/// Start of the popover: both taken from the run's current settings. A missing
/// bound rests on the default (unknown default: null).
WorkflowRunSettingsDraft initialWorkflowRunSettingsDraft(WorkflowRun run) =>
    WorkflowRunSettingsDraft(
      model: workflowRunSettingsModelOf(run.subagentModel),
      bound: run.concurrencyLimit ?? workflowRunDefaultConcurrency(run),
    );

/// Bound normalization: EQUAL to the default means "no own bound"; above the
/// default is a real number.
int? _normalizedBound(int? bound, int? defaultConcurrency) {
  if (bound == null) return null;
  return bound == defaultConcurrency ? null : bound;
}

/// What Apply sends: only the CHANGED items. Models compare by canonical string
/// (changing only the thinking level counts); back to session model sends null;
/// a bound equal to the default sends null. Nothing changed: null (Apply
/// disabled).
WorkflowRunSettingsChange? workflowRunSettingsChange(
  WorkflowRunSettingsDraft initial,
  WorkflowRunSettingsDraft draft,
  int? defaultConcurrency,
) {
  final fromModel = workflowRunSettingsModelCanonical(initial.model);
  final toModel = workflowRunSettingsModelCanonical(draft.model);
  final modelChanged = fromModel != toModel;
  final fromBound = _normalizedBound(initial.bound, defaultConcurrency);
  final toBound = _normalizedBound(draft.bound, defaultConcurrency);
  final boundChanged = fromBound != toBound;
  if (!modelChanged && !boundChanged) return null;
  return WorkflowRunSettingsChange(
    hasSubagentModel: modelChanged,
    subagentModel: modelChanged ? toModel : null,
    hasMaxConcurrency: boundChanged,
    maxConcurrency: boundChanged ? toBound : null,
  );
}

/// Stepper clamp: floor 1, integer, NO ceiling (default is a start, not a roof).
int clampWorkflowRunSettingsBound(num value) =>
    value.floor() < 1 ? 1 : value.floor();

bool _isConcurrencyOnlyChange(WorkflowRunSettingsChange? change) =>
    change != null && change.keyCount == 1 && change.hasMaxConcurrency;

/// Message id of the consequence sentence by run status. Nothing changed: null
/// (no consequence to speak). A RUNNING run with a concurrency-only change takes
/// effect in place (no stop, no restart): the one case the default "will stop
/// the current run" would lie. `pending` is not included (its engine may not be
/// built; falls back to a real amendment).
String? workflowRunSettingsConsequenceId(
    RunStatus status, WorkflowRunSettingsChange? change) {
  if (change == null) return null;
  if (status == RunStatus.running && _isConcurrencyOnlyChange(change)) {
    return 'chat.toolCall.workflow.run.settings.consequence.concurrencyLive';
  }
  switch (status) {
    case RunStatus.pending:
      return 'chat.toolCall.workflow.run.settings.consequence.pending';
    case RunStatus.stopped:
      return 'chat.toolCall.workflow.run.settings.consequence.stopped';
    case RunStatus.errored:
      return 'chat.toolCall.workflow.run.settings.consequence.errored';
    case RunStatus.running:
    case RunStatus.completed:
      return 'chat.toolCall.workflow.run.settings.consequence.running';
  }
}

/// Same capability-absent fault as Stop / Resume (gateway reasonCode for
/// V4CapabilityUnsupportedError).
const String _capabilityUnsupportedFault =
    'fault.command.capabilityUnsupported';

/// WORKFLOW_RUN_SETTINGS_REJECTED_FAULT_PREFIX and the rejection reason enum
/// (zcode-protocol-v4/workflow-run-settings-command.ts, verified against
/// zai-org/ZCode v4.0.0). Unknown suffixes fall to `generic`, never to a
/// crash.
const String workflowRunSettingsRejectedFaultPrefix =
    'fault.command.workflowRunSettingsRejected.';
const Set<String> _knownRejectionReasons = {
  'not_found',
  'not_configurable',
  'unchanged',
  'script_missing',
  'model_unavailable',
  'compile_failed',
  'missing_boundaries',
  'start_failed',
};

/// Command ack subset used here.
class CommandAck {
  const CommandAck({required this.status, this.reasonCode, this.message});
  final String status;
  final String? reasonCode;
  final String? message;
}

class WorkflowRunSettingsRejection {
  const WorkflowRunSettingsRejection(
      {required this.reason, required this.code, this.message});

  /// In-vocabulary reason, or `unsupported` (capability absent) / `generic`.
  final String reason;

  /// Raw reasonCode (ack.status when absent).
  final String code;

  /// Human-readable detail carried by the ACK.
  final String? message;
}

/// accepted / noop are not rejections: null; the rest looks up the vocabulary
/// by fault prefix.
WorkflowRunSettingsRejection? describeWorkflowRunSettingsRejection(
    CommandAck ack) {
  if (ack.status == 'accepted' || ack.status == 'noop') return null;
  final code = ack.reasonCode ?? ack.status;
  var reason = 'generic';
  if (ack.reasonCode == _capabilityUnsupportedFault) {
    reason = 'unsupported';
  } else if (ack.reasonCode != null &&
      ack.reasonCode!.startsWith(workflowRunSettingsRejectedFaultPrefix)) {
    final suffix = ack.reasonCode!
        .substring(workflowRunSettingsRejectedFaultPrefix.length);
    if (_knownRejectionReasons.contains(suffix)) reason = suffix;
  }
  final message = ack.message;
  return WorkflowRunSettingsRejection(
      reason: reason,
      code: code,
      message: message == null || message.isEmpty ? null : message);
}

String workflowRunSettingsRejectionMessageId(WorkflowRunSettingsRejection r) =>
    'chat.toolCall.workflow.run.settings.rejection.${r.reason}';

/// Detail block: start_failed's reason is already inside the sentence
/// (`{message}`), not repeated; other rejections with a message (compile_failed
/// diagnostics) go in the bounded mono block.
String? workflowRunSettingsRejectionDetail(WorkflowRunSettingsRejection r) =>
    r.reason == 'start_failed' ? null : r.message;
