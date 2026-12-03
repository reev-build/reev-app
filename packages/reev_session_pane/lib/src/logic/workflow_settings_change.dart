// ============================================================
// The settings round's two texts
// ============================================================
// One "configure" leaves two records: the transcript line above the new run's
// card ("Settings changed · subagents on X · at most N at once"), and the
// detail page's provenance block "Settings changed by you" with its from -> to
// rows. Both read the same `amend` metadata; the wording rules live here once.
// Pure functions + injected formatMessage / providerName, same discipline as
// subagent_model_label.dart. Port of zcode
// components/workflow-timeline/workflowSettingsChange.ts.

import 'subagent_model_label.dart';

/// `workflowSettingsAmendMetaSchema` (zcode workflow-row-meta.ts): the amend
/// metadata a settings run carries. Every field optional; an absent setting
/// was not touched this round.
class WorkflowSettingsAmendMeta {
  const WorkflowSettingsAmendMeta({
    this.predecessorRunId,
    this.subagentModelFrom,
    this.subagentModelTo,
    this.maxConcurrencyFrom,
    this.maxConcurrencyTo,
    this.ceiling,
  });

  /// The run this one amends (lineage; the card never shows it).
  final String? predecessorRunId;

  /// Canonical subagent model before/after; undefined end = session model.
  final String? subagentModelFrom;
  final String? subagentModelTo;

  /// Concurrency bound before/after; undefined end = the default.
  final int? maxConcurrencyFrom;
  final int? maxConcurrencyTo;

  /// `ceiling`: the default concurrency. The key name predates the words
  /// "default concurrency" (kept from the original).
  final int? ceiling;

  bool get touchesModel => subagentModelFrom != null || subagentModelTo != null;

  /// The original gates the model segment on `subagentModel !== undefined`,
  /// where the whole {from,to} pair is absent when untouched. With flattened
  /// fields, "untouched" is both ends absent.
  bool get touchesLimit => maxConcurrencyFrom != null || maxConcurrencyTo != null;
}

/// The screen name: just the name (the level stays in the tooltip), the same
/// word as the card's model segment.
String _modelName(String canonical, WorkflowSubagentModelDeps deps) =>
    describeWorkflowSubagentModel(canonical, deps).name;

/// Transcript-line segments (no leading "Settings changed", no trailing time):
/// only changed settings appear, model before limit. A limit `to` that is
/// absent or equals the default (`ceiling`) both read as "back to the
/// default"; any other number, even above the default, says itself.
List<String> workflowSettingsChangeSegments(
  WorkflowSettingsAmendMeta amend,
  WorkflowSubagentModelDeps deps,
) {
  final format = deps.formatMessage;
  final segments = <String>[];
  if (amend.touchesModel) {
    final to = amend.subagentModelTo;
    segments.add(
      to == null
          ? format('chatToolCallWorkflowSettingsChangeModelSession')
          : format(
              'chatToolCallWorkflowSettingsChangeModel',
              {'model': _modelName(to, deps)},
            ),
    );
  }
  if (amend.touchesLimit) {
    final to = amend.maxConcurrencyTo;
    final atDefault = to == null || to == amend.ceiling;
    segments.add(
      atDefault
          ? format('chatToolCallWorkflowSettingsChangeLimitDefault')
          : format(
              'chatToolCallWorkflowSettingsChangeLimit', {'n': '$to'}),
    );
  }
  return segments;
}

/// One from -> to row of the detail page's provenance block.
class WorkflowSettingsProvenanceRow {
  const WorkflowSettingsProvenanceRow({
    required this.key,
    required this.label,
    required this.value,
  });

  /// 'model' | 'limit' (kept as String, the original's literal union).
  final String key;
  final String label;

  /// "{from} → {to}".
  final String value;
}

/// Provenance rows. An absent end writes the default: the model writes
/// "session model", the limit writes the default (with the number when known,
/// "default 13 → 4"). An end equal to the default writes the default too; an
/// end above the default says the number.
List<WorkflowSettingsProvenanceRow> workflowSettingsProvenanceRows(
  WorkflowSettingsAmendMeta amend,
  WorkflowSubagentModelDeps deps,
) {
  final format = deps.formatMessage;
  final rows = <WorkflowSettingsProvenanceRow>[];
  if (amend.touchesModel) {
    String end(String? canonical) => canonical == null
        ? format('chatWorkflowLaunchSettingsSessionModel')
        : _modelName(canonical, deps);
    rows.add(WorkflowSettingsProvenanceRow(
      key: 'model',
      label: format('chatWorkflowLaunchSettingsModel'),
      value: '${end(amend.subagentModelFrom)} → ${end(amend.subagentModelTo)}',
    ));
  }
  if (amend.touchesLimit) {
    final defaultConcurrency = amend.ceiling;
    String end(int? bound) => bound != null && bound != defaultConcurrency
        ? '$bound'
        : defaultConcurrency == null
            ? format('chatWorkflowLaunchSettingsDefaultLimit')
            : format(
                'chatWorkflowLaunchSettingsDefaultLimitValue',
                {'n': '$defaultConcurrency'},
              );
    rows.add(WorkflowSettingsProvenanceRow(
      key: 'limit',
      label: format('chatWorkflowLaunchSettingsLimit'),
      value:
          '${end(amend.maxConcurrencyFrom)} → ${end(amend.maxConcurrencyTo)}',
    ));
  }
  return rows;
}
