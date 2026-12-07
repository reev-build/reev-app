// Port of workflow-timeline/workflowAskSettings.ts: the two adjustable run
// settings in the confirmation window. Same draft and same "what changed" rule
// as the settings popover; only the start and the exit differ. The start reads
// THIS CALL's input (normalized by the CLI resolveInput); the exit is the Allow
// reply's `content`, in the tool's own field names and three states.
import 'workflow_run_settings.dart';

/// createWorkflowInput.readWorkflowSubagentModel (verified against
/// zai-org/ZCode v4.0.0): reads the tool input's `subagent_model`, a trimmed
/// non-empty string (Amend's null and absent both mean "no model to say").
String? readWorkflowSubagentModel(Object? input) {
  if (input is! Map) return null;
  final v = input['subagent_model'];
  return v is String && v.trim().isNotEmpty ? v : null;
}

/// createWorkflowInput.readWorkflowMaxConcurrency (verified against
/// zai-org/ZCode v4.0.0): reads `max_concurrency` as a positive integer
/// (Amend's null and absent both mean "no limit to say"). The double branch
/// is the Dart interop superset of the original's Number.isInteger check.
int? readWorkflowMaxConcurrency(Object? input) {
  if (input is! Map) return null;
  final v = input['max_concurrency'];
  if (v is int && v >= 1) return v;
  if (v is double && v >= 1 && v == v.floorToDouble()) return v.toInt();
  return null;
}

/// Allow reply `content`: only changed fields; null value = back to default
/// (session model / default concurrency). Keys present only when changed.
class WorkflowAskSettingsContent {
  const WorkflowAskSettingsContent({
    this.hasSubagentModel = false,
    this.subagentModel,
    this.hasMaxConcurrency = false,
    this.maxConcurrency,
  });
  final bool hasSubagentModel;
  final String? subagentModel;
  final bool hasMaxConcurrency;
  final int? maxConcurrency;

  /// Wire form with the tool's own field names (null values kept).
  Map<String, Object?> toJson() => {
        if (hasSubagentModel) 'subagent_model': subagentModel,
        if (hasMaxConcurrency) 'max_concurrency': maxConcurrency,
      };
}

/// Start: the input's values. Model absent = session model; bound absent = the
/// default concurrency ("no bound of its own" is that number on the stepper);
/// default unknown too = null (stepper blank; typing a number sets a bound).
WorkflowRunSettingsDraft initialWorkflowAskSettingsDraft(
        Object? input, int? defaultConcurrency) =>
    WorkflowRunSettingsDraft(
      model: workflowRunSettingsModelOf(readWorkflowSubagentModel(input)),
      bound: readWorkflowMaxConcurrency(input) ?? defaultConcurrency,
    );

/// Exit: changed fields -> reply content; nothing changed -> null (Allow
/// carries only the optionId as before). Rules are the popover's: only a
/// thinking-level change counts as a model change; a bound equal to the default
/// sends null (above the default is a real number).
WorkflowAskSettingsContent? workflowAskSettingsContent(
  WorkflowRunSettingsDraft initial,
  WorkflowRunSettingsDraft draft,
  int? defaultConcurrency,
) {
  final change = workflowRunSettingsChange(initial, draft, defaultConcurrency);
  if (change == null) return null;
  return WorkflowAskSettingsContent(
    hasSubagentModel: change.hasSubagentModel,
    subagentModel: change.subagentModel,
    hasMaxConcurrency: change.hasMaxConcurrency,
    maxConcurrency: change.maxConcurrency,
  );
}

/// Which line changed (the changed line is bold with "was ...").
({bool model, bool bound}) workflowAskSettingsChangedLines(
  WorkflowRunSettingsDraft initial,
  WorkflowRunSettingsDraft draft,
  int? defaultConcurrency,
) {
  final content =
      workflowAskSettingsContent(initial, draft, defaultConcurrency);
  return (
    model: content?.hasSubagentModel ?? false,
    bound: content?.hasMaxConcurrency ?? false
  );
}
