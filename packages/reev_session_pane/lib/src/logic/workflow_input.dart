/// Workflow tool input readers, ported verbatim from
/// ui/src/ToolCallBlocks/renderers/createWorkflowInput.ts, save-workflow.tsx,
/// createWorkflowHoleInput.ts, workflowToolNames.ts and
/// lib/permissionRequest.ts. Same input-channel discipline: one read rule,
/// consumed by the chat card, the run confirmation block, and the save gate.
library;

import 'dart:convert';

bool isPlainRecord(Object? value) => value is Map;

String? readTrimmedString(Object? value) {
  if (value is! String) return null;
  final trimmed = value.trim();
  return trimmed.isEmpty ? null : trimmed;
}

String? readWorkflowName(Object? input) =>
    isPlainRecord(input) ? readTrimmedString((input as Map)['name']) : null;

String? readWorkflowScript(Object? input) {
  if (!isPlainRecord(input)) return null;
  final script = (input as Map)['script'];
  return script is String && script.isNotEmpty ? script : null;
}

String? readWorkflowAmendTarget(Object? input) =>
    isPlainRecord(input) ? readTrimmedString((input as Map)['run_id']) : null;

class WorkflowAmendPredecessor {
  const WorkflowAmendPredecessor({this.status, this.name});
  final String? status;
  final String? name;
}

WorkflowAmendPredecessor? readWorkflowAmendPredecessor(Object? input) {
  if (!isPlainRecord(input)) return null;
  final predecessor = (input as Map)['predecessor'];
  if (!isPlainRecord(predecessor)) return null;
  final p = predecessor as Map;
  return WorkflowAmendPredecessor(
    status: readTrimmedString(p['status']),
    name: readTrimmedString(p['name']),
  );
}

/// Positive integers only: an explicit null (Amend "remove the cap") and an
/// absent field read the same on the confirmation window - no row.
int? readWorkflowMaxConcurrency(Object? input) {
  if (!isPlainRecord(input)) return null;
  final value = (input as Map)['max_concurrency'];
  return value is int && value > 0 ? value : null;
}

class WorkflowRetuneCall {
  const WorkflowRetuneCall({required this.runId, required this.requested});
  final String runId;

  /// The requested cap; null lifts the run's own bound. NOT floored: the
  /// value the model sent (see the original comment).
  final int? requested;
}

WorkflowRetuneCall? readWorkflowRetuneCall(Object? input) {
  if (!isPlainRecord(input)) return null;
  final record = input as Map;
  final runId = readWorkflowAmendTarget(input);
  if (runId == null) return null;
  final bound = record['max_concurrency'];
  final int? requested;
  if (bound == null) {
    // Key absent: not a retune. Explicit null: lift the run's own bound.
    if (!record.containsKey('max_concurrency')) return null;
    requested = null;
  } else {
    final value = readWorkflowMaxConcurrency(input);
    if (value == null) return null;
    requested = value;
  }
  // Any other intent makes this more than a concurrency retune.
  if (readWorkflowScript(input) != null ||
      readTrimmedString(record['path']) != null) {
    return null;
  }
  if (record['subagent_model'] != null || record['name'] != null) return null;
  return WorkflowRetuneCall(runId: runId, requested: requested);
}

String? readWorkflowSubagentModel(Object? input) =>
    isPlainRecord(input) ? readTrimmedString((input as Map)['subagent_model']) : null;

/// True when the script names models for some subagents (CLI-backfilled
/// model_bindings): the model line switches to the "by default" wording.
bool workflowScriptNamesModels(Object? input) =>
    isPlainRecord(input) &&
    isPlainRecord((input as Map)['model_bindings']) &&
    (input['model_bindings'] as Map).isNotEmpty;

class WorkflowAdjustableSettings {
  const WorkflowAdjustableSettings(
      {required this.subagentModel, this.defaultConcurrency});

  /// The host can resolve window-picked models; false: the model line is a
  /// plain sentence.
  final bool subagentModel;

  /// Default concurrency D (wire key concurrency_ceiling). Not a cap.
  final int? defaultConcurrency;
}

WorkflowAdjustableSettings? readWorkflowAdjustableSettings(Object? input) {
  if (!isPlainRecord(input)) return null;
  final block = (input as Map)['adjustable_settings'];
  if (!isPlainRecord(block)) return null;
  final b = block as Map;
  final defaultConcurrency = b['concurrency_ceiling'];
  return WorkflowAdjustableSettings(
    subagentModel: b['subagent_model'] == true,
    defaultConcurrency:
        defaultConcurrency is int && defaultConcurrency > 0
            ? defaultConcurrency
            : null,
  );
}

/// This amend inherits the predecessor's script. Confirmation window reads
/// the CLI-backfilled input (predecessor.script_inherited); the chat card
/// reads the model-sent input (both script sources absent).
bool readWorkflowAmendScriptInherited(Object? input) {
  if (!isPlainRecord(input)) return false;
  final record = input as Map;
  final predecessor = record['predecessor'];
  if (isPlainRecord(predecessor) &&
      (predecessor as Map)['script_inherited'] == true) {
    return true;
  }
  return readWorkflowScript(input) == null &&
      readTrimmedString(record['path']) == null;
}

/// Predecessor still in flight (pending / running): the amend stops it.
bool isWorkflowAmendPredecessorLive(WorkflowAmendPredecessor? predecessor) =>
    predecessor?.status == 'running' || predecessor?.status == 'pending';

class WorkflowSavedSource {
  const WorkflowSavedSource({
    required this.name,
    this.path,
    this.scope,
    this.args = const {},
  });
  final String name;
  final String? path;
  final String? scope;

  /// Validated args bag; never null.
  final Map<String, Object?> args;
}

WorkflowSavedSource? readWorkflowSaved(Object? input) {
  if (!isPlainRecord(input)) return null;
  final saved = (input as Map)['saved'];
  if (!isPlainRecord(saved)) return null;
  final s = saved as Map;
  // No name, no source: the name is this source's identity.
  final name = s['name'] is String ? (s['name'] as String).trim() : '';
  if (name.isEmpty) return null;
  return WorkflowSavedSource(
    name: name,
    path: readTrimmedString(s['path']),
    scope: readTrimmedString(s['scope']),
    args: isPlainRecord(s['args'])
        ? Map<String, Object?>.from(s['args'] as Map)
        : const {},
  );
}

/// Display form for args / defaults: strings verbatim (quotes would add
/// noise), everything else JSON.
String formatWorkflowArgValue(Object? value) {
  if (value is String) return value;
  try {
    return jsonEncode(value);
  } catch (_) {
    return '$value';
  }
}

// --- SaveWorkflow (save-workflow.tsx) --------------------------------------

class WorkflowArgDeclaration {
  const WorkflowArgDeclaration({
    required this.name,
    this.type,
    this.description,
    this.required = false,
    this.hasDefault = false,
    this.defaultValue,
  });
  final String name;
  final String? type;
  final String? description;
  final bool required;

  /// Whether `default` is present: `default: false` differs from no default.
  final bool hasDefault;
  final Object? defaultValue;
}

class SaveWorkflowInput {
  const SaveWorkflowInput({
    this.name,
    this.description,
    this.whenToUse,
    this.path,
    this.scope,
    this.shadowing,
    this.overwrite = false,
    this.script,
    this.args = const [],
  });
  final String? name;
  final String? description;
  final String? whenToUse;
  final String? path;
  final String? scope;

  /// 'hides_global' | 'hidden_by_project'.
  final String? shadowing;

  /// Only an explicit true means overwrite: the window never asserts an
  /// existing file on the user's behalf.
  final bool overwrite;
  final String? script;
  final List<WorkflowArgDeclaration> args;
}

List<WorkflowArgDeclaration> readArgDeclarations(Object? value) {
  if (!isPlainRecord(value)) return const [];
  final declarations = <WorkflowArgDeclaration>[];
  for (final entry in (value as Map).entries) {
    final declaration = entry.value;
    if (!isPlainRecord(declaration)) continue;
    final d = declaration as Map;
    declarations.add(WorkflowArgDeclaration(
      name: '${entry.key}',
      type: readTrimmedString(d['type']),
      description: readTrimmedString(d['description']),
      required: d['required'] == true,
      hasDefault: d.containsKey('default'),
      defaultValue: d['default'],
    ));
  }
  return declarations;
}

SaveWorkflowInput readSaveWorkflowInput(Object? input) {
  final record = isPlainRecord(input) ? input as Map : const {};
  final shadowing = record['shadowing'];
  final script = record['script'];
  return SaveWorkflowInput(
    name: readTrimmedString(record['name']),
    description: readTrimmedString(record['description']),
    whenToUse: readTrimmedString(record['whenToUse']),
    path: readTrimmedString(record['path']),
    scope: readTrimmedString(record['scope']),
    shadowing: shadowing == 'hides_global' || shadowing == 'hidden_by_project'
        ? shadowing as String
        : null,
    overwrite: record['overwrite'] == true,
    script: script is String && script.isNotEmpty ? script : null,
    args: readArgDeclarations(record['args']),
  );
}

// --- FillWorkflowHole (createWorkflowHoleInput.ts) --------------------------

class WorkflowHoleTarget {
  const WorkflowHoleTarget(
      {this.runId, this.holeId, this.name, this.draftPath, this.line});
  final String? runId;
  final String? holeId;
  final String? name;
  final String? draftPath;
  final int? line;
}

/// Display fill block (display.fill), unparsed.
class WorkflowDisplayFill {
  const WorkflowDisplayFill(
      {required this.siteId, required this.name, this.draftPath, this.line});
  final String siteId;
  final String name;
  final String? draftPath;
  final int? line;
}

WorkflowHoleTarget? readWorkflowHoleTarget(Object? input,
    [WorkflowDisplayFill? fill]) {
  if (!isPlainRecord(input)) return null;
  final record = input as Map;
  final hole = record['hole'];
  final holeMap = isPlainRecord(hole) ? hole as Map : null;
  final line = fill?.line ?? holeMap?['line'];
  return WorkflowHoleTarget(
    runId: readTrimmedString(record['run_id']),
    holeId: readTrimmedString(record['hole_id']) ??
        (fill == null ? null : readTrimmedString(fill.siteId)),
    name: readTrimmedString(fill?.name) ??
        (holeMap == null ? null : readTrimmedString(holeMap['name'])),
    draftPath: readTrimmedString(fill?.draftPath) ??
        (holeMap == null ? null : readTrimmedString(holeMap['draft_path'])),
    line: line is int && line > 0 ? line : null,
  );
}

// --- Tool names (workflowToolNames.ts) --------------------------------------

String _normalizeToolToken(Object? value) => value is String
    ? value.toLowerCase().replaceAll(RegExp(r'[^a-z0-9]'), '')
    : '';

/// The name carriers the original checks: toolName/kind/title fields plus
/// raw.toolName/tool_name/name.
bool matchesWorkflowToolName(String token,
    {String? toolName, String? kind, String? title, Object? raw}) {
  final names = <Object?>[toolName, kind, title];
  if (isPlainRecord(raw)) {
    final r = raw as Map;
    names.addAll([r['toolName'], r['tool_name'], r['name']]);
  }
  return names.any((value) => _normalizeToolToken(value) == token);
}

bool isAmendWorkflowToolCall(
        {String? toolName, String? kind, String? title, Object? raw}) =>
    matchesWorkflowToolName('amendworkflow',
        toolName: toolName, kind: kind, title: title, raw: raw);

bool isFillWorkflowHoleToolCall(
        {String? toolName, String? kind, String? title, Object? raw}) =>
    matchesWorkflowToolName('fillworkflowhole',
        toolName: toolName, kind: kind, title: title, raw: raw);

bool isSaveWorkflowToolCall(
        {String? toolName, String? kind, String? title, Object? raw}) =>
    matchesWorkflowToolName('saveworkflow',
        toolName: toolName, kind: kind, title: title, raw: raw);

// --- permissionRequest.ts ---------------------------------------------------

enum PermissionOptionDisplayKind {
  allowOnce,
  allowAlways,
  rejectOnce,
  rejectAlways,
  custom,
}

PermissionOptionDisplayKind getPermissionOptionDisplayKind(String kind) {
  final normalizedKind = kind.trim().toLowerCase();
  final isAllow =
      normalizedKind.contains('allow') || normalizedKind.contains('approve');
  final isReject =
      normalizedKind.contains('reject') || normalizedKind.contains('deny');
  final isAlways = normalizedKind.contains('always');
  if (isAllow && isAlways) return PermissionOptionDisplayKind.allowAlways;
  if (isAllow) return PermissionOptionDisplayKind.allowOnce;
  if (isReject && isAlways) return PermissionOptionDisplayKind.rejectAlways;
  if (isReject) return PermissionOptionDisplayKind.rejectOnce;
  return PermissionOptionDisplayKind.custom;
}
