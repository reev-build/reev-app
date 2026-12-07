// Port of workflow-timeline/subagent-model-label.ts: the WORD for a subagent
// model. The run stores a canonical `providerId/modelId[$level]` for machines;
// a team-plan providerId is a UUID, so the three surfaces (confirm window, run
// card, detail pane) share this one pure function. The canonical string lives
// only in the tooltip. Pure: injected formatMessage / providerName.
import 'model_picker_codec.dart';
import 'thought_levels.dart' as thought_levels;

typedef FormatMessage = String Function(String id,
    [Map<String, Object>? values]);

class WorkflowSubagentModelLabel {
  const WorkflowSubagentModelLabel(
      {required this.name, required this.canonical, this.level});

  /// On-screen model name; NEVER contains a providerId.
  final String name;

  /// Localized reasoning level word; absent without `$level`.
  final String? level;

  /// Canonical string (trimmed), tooltip only.
  final String canonical;
}

class WorkflowSubagentModelDeps {
  const WorkflowSubagentModelDeps({
    required this.formatMessage,
    this.providerName,
    this.thoughtLevelLabelId = thought_levels.thoughtLevelLabelId,
  });
  final FormatMessage formatMessage;

  /// providerId -> provider name from the session model list. Unresolved falls
  /// back to the bare modelId, deliberately: never show a providerId.
  final String? Function(String providerId)? providerName;
  final ThoughtLevelLabelId thoughtLevelLabelId;
}

/// Fallback naming when the structure does not parse: drop the `providerId/`
/// prefix and the `$level` suffix.
String _fallbackName(String canonical) {
  final separator = canonical.indexOf('/');
  final rest = separator > 0 ? canonical.substring(separator + 1) : canonical;
  final level = rest.indexOf(r'$');
  final name = level > 0 ? rest.substring(0, level) : rest;
  return name.isNotEmpty ? name : canonical;
}

/// Canonical string -> on-screen words. Parse failures never throw: the UI is
/// not a second parser, so it falls back to the bare modelId.
WorkflowSubagentModelLabel describeWorkflowSubagentModel(
  String canonical,
  WorkflowSubagentModelDeps deps,
) {
  final trimmed = canonical.trim();
  ParsedModelPicker? parsed;
  try {
    parsed = parseModelPickerValue(trimmed);
  } on FormatException {
    parsed = null;
  }
  if (parsed == null) {
    return WorkflowSubagentModelLabel(
        canonical: trimmed, name: _fallbackName(trimmed));
  }
  // A provider name equal to the providerId is the very thing we block.
  final resolved = deps.providerName?.call(parsed.providerId)?.trim();
  final providerName =
      resolved == null || resolved == parsed.providerId ? null : resolved;
  final name =
      formatProviderModelLabel(parsed.providerId, providerName, parsed.modelId);
  final rawLevel = parsed.reasoningLevel;
  if (rawLevel == null)
    return WorkflowSubagentModelLabel(canonical: trimmed, name: name);
  // Same table as the thought control; values not in it show raw.
  final labelId = deps.thoughtLevelLabelId(rawLevel);
  return WorkflowSubagentModelLabel(
    canonical: trimmed,
    level: labelId == null ? rawLevel : deps.formatMessage(labelId),
    name: name,
  );
}

/// One sentence for model and level: no level is just the model name.
String workflowSubagentModelText(
        FormatMessage format, WorkflowSubagentModelLabel label) =>
    label.level == null
        ? label.name
        : format('chat.toolCall.workflow.subagentModel.withLevel',
            {'level': label.level!, 'model': label.name});

/// Tooltip shared by the three surfaces: one explanatory sentence, a newline,
/// then the canonical string (only appears here).
String workflowSubagentModelTooltip(
    FormatMessage format, WorkflowSubagentModelLabel label) {
  final explained = format('chat.toolCall.workflow.subagentModel.tooltip',
      {'model': workflowSubagentModelText(format, label)});
  return '$explained\n${label.canonical}';
}

/// Card and pane want the name only (level stays in the tooltip) and the
/// tooltip. Absent when the run named no model: following the session model is
/// the norm.
({String name, String title})? workflowSubagentModelCardLabel(
  String? canonical,
  WorkflowSubagentModelDeps deps,
) {
  if (canonical == null) return null;
  final label = describeWorkflowSubagentModel(canonical, deps);
  return (
    name: label.name,
    title: workflowSubagentModelTooltip(deps.formatMessage, label)
  );
}

/// Model words for spine subagent rows: actors whose persona named a model, by
/// instance key `siteId@ordinal`. Actors on the run model are not in the map.
Map<String, ({String name, String canonical})> workflowActorModelLabels(
  List<({String siteId, int ordinal, String? model})>? actors,
  WorkflowSubagentModelDeps deps,
) {
  final labels = <String, ({String name, String canonical})>{};
  for (final actor
      in actors ?? const <({String siteId, int ordinal, String? model})>[]) {
    if (actor.model == null) continue;
    final label = describeWorkflowSubagentModel(actor.model!, deps);
    labels['${actor.siteId}@${actor.ordinal}'] =
        (name: label.name, canonical: label.canonical);
  }
  return labels;
}
