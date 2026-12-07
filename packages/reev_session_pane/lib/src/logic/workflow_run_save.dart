// Port of components/workflow-timeline/workflowRunSave.ts (pure logic),
// project-workflow/contract.ts (controller seam), and
// store/workflowRunSavedStore.ts (read cache). Seams are closed interfaces:
// the app supplies the real controller (RPC `workflows/forRun`,
// `workflows/save`, the launcher); the pane never talks to the agent.
import 'package:flutter/foundation.dart';

const int savedWorkflowNameMaxChars = 64;
final RegExp _namePattern = RegExp(r'^[A-Za-z0-9_.-]+$');

bool isValidSavedWorkflowNameText(String name) {
  if (name.isEmpty || name.length > savedWorkflowNameMaxChars) return false;
  if (!_namePattern.hasMatch(name)) return false;
  return name.replaceAll('.', '').isNotEmpty;
}

enum SavedWorkflowScope { project, global }

String savedWorkflowPathPreview(SavedWorkflowScope scope, String name) {
  final file = '$name.dwf.ts';
  return scope == SavedWorkflowScope.global
      ? '~/.zcode/workflows/$file'
      : '.zcode/workflows/$file';
}

class WorkflowSaveDraft {
  const WorkflowSaveDraft({
    required this.name,
    required this.scope,
    required this.description,
  });
  final String name;
  final SavedWorkflowScope scope;
  final String description;

  WorkflowSaveDraft copyWith(
          {String? name, SavedWorkflowScope? scope, String? description}) =>
      WorkflowSaveDraft(
        name: name ?? this.name,
        scope: scope ?? this.scope,
        description: description ?? this.description,
      );
}

WorkflowSaveDraft initialWorkflowSaveDraft(
    {String? runName, SavedWorkflowScope? scope}) {
  final trimmed = runName?.trim() ?? '';
  return WorkflowSaveDraft(
    name: isValidSavedWorkflowNameText(trimmed) ? trimmed : '',
    scope: scope ?? SavedWorkflowScope.project,
    description: trimmed,
  );
}

bool _isZh(String locale) => locale.toLowerCase().startsWith('zh');

/// The user message the lead sends ("distill and save"). The original has a
/// zh and an en body; the pane ships en + ar, and every non-zh locale takes
/// the en body exactly like the original (isZh false).
String buildWorkflowSaveRequestPrompt({
  required String locale,
  required String runId,
  String? runName,
  required String name,
  required SavedWorkflowScope scope,
  required String description,
}) {
  final n = name.trim();
  final d = description.trim();
  final rn = runName?.trim();
  final hasRun = rn != null && rn.isNotEmpty;
  if (_isZh(locale)) {
    final target = scope == SavedWorkflowScope.global
        ? '保存为全局工作流（scope: "global"）'
        : '保存到本项目';
    return [
      '请把刚跑完的工作流${hasRun ? '「$rn」' : ''}提炼成可以复用的工作流，用 SaveWorkflow $target：',
      '1. 脚本以这次运行实际执行的那一份为准，不要改动它的逻辑。',
      '2. 把两次运行之间会变化的值抽成 args（写好说明与合理默认值），并补齐 description 与 whenToUse。',
      n.isNotEmpty ? '3. 名字用 `$n`。' : '3. 名字请你来取（只能用字母、数字和 - _ .）。',
      if (d.isNotEmpty) '4. 说明可以参考：$d',
      '5. 调用 SaveWorkflow 时带上 run_id: "$runId"——这次运行要据此认出自己已被保存。',
    ].join('\n');
  }
  final target = scope == SavedWorkflowScope.global
      ? 'save it as a global workflow (scope: "global")'
      : 'save it to this project';
  return [
    'Please distill the workflow that just finished${hasRun ? ' ("$rn")' : ''} into a reusable one and $target with SaveWorkflow:',
    '1. Use the script this run actually executed; do not change its logic.',
    '2. Lift the values that change between runs into args (with descriptions and sensible defaults), and write description and whenToUse.',
    n.isNotEmpty
        ? '3. Name it `$n`.'
        : '3. Pick the name yourself (letters, digits and - _ . only).',
    if (d.isNotEmpty) '4. For the description, start from: $d',
    '5. Pass run_id: "$runId" to SaveWorkflow, so that run can tell it has been saved.',
  ].join('\n');
}

// ---------------- contract seam ----------------

/// INFERRED shape of ZCodeSavedWorkflowEntry from usage (name, scope, args,
/// description). `args` maps declared arg names to their declarations.
class SavedWorkflowEntry {
  const SavedWorkflowEntry({
    required this.name,
    required this.scope,
    this.description,
    this.args,
  });
  final String name;
  final SavedWorkflowScope scope;
  final String? description;
  final Map<String, Object?>? args;
}

class WorkflowsForRunCandidate {
  const WorkflowsForRunCandidate({required this.name, this.scope});
  final String name;
  final SavedWorkflowScope? scope;
}

/// workflows/save result: ok, or a reason (`target_exists` is not a failure,
/// it means overwrite has not been confirmed yet).
class WorkflowsSaveResult {
  const WorkflowsSaveResult.ok(
      {required String this.name, required SavedWorkflowScope this.scope})
      : ok = true,
        reason = null,
        detail = null;
  const WorkflowsSaveResult.failed(String this.reason, {this.detail})
      : ok = false,
        name = null,
        scope = null;
  final bool ok;
  final String? name;
  final SavedWorkflowScope? scope;
  final String? reason;
  final String? detail;
}

class WorkflowRunSaveSubmit {
  const WorkflowRunSaveSubmit({
    required this.name,
    required this.scope,
    required this.description,
    this.overwrite = false,
  });
  final String name;
  final SavedWorkflowScope scope;
  final String description;
  final bool overwrite;
}

enum SavedWorkflowLaunchErrorReason { unsupported, generic, other }

class SavedWorkflowLaunchError {
  const SavedWorkflowLaunchError(this.reason, this.code,
      {this.message, this.reasonKey});
  final SavedWorkflowLaunchErrorReason reason;
  final String code;
  final String? message;

  /// The i18n suffix for `workflows.hub.launch.error.<key>` (the rejection
  /// vocabulary is open on the wire).
  final String? reasonKey;
}

/// Closed seam for the shared controller (useWorkflowRunSave).
abstract class WorkflowRunSaveController extends Listenable {
  WorkflowRunSavedState? get saved;
  SavedWorkflowEntry? get entry;
  Map<String, Object?>? get runArgs;
  bool get directSaveUnsupported;
  bool get scopeLocked;
  bool get saving;
  Future<WorkflowsSaveResult> save(WorkflowRunSaveSubmit input);
  Future<bool> checkNameTaken(String name, SavedWorkflowScope scope);
  bool get launching;
  SavedWorkflowLaunchError? get launchError;
  void clearLaunchError();
  Future<SavedWorkflowLaunchError?> launch(
      SavedWorkflowEntry entry, Map<String, Object?> args);
}

/// Shell-level landing points (savedWorkflowHubContext). Absent = the chip is
/// plain text and a launch does not navigate.
abstract class SavedWorkflowHub {
  void openWorkflow({required String name, required SavedWorkflowScope scope});
  void navigateToRun(String sessionId);
}

// ---------------- read cache ----------------

enum WorkflowRunSavedStatus { loading, ready, unsupported, error }

class WorkflowRunSavedState {
  const WorkflowRunSavedState(this.status, {this.entry, this.runArgs});
  final WorkflowRunSavedStatus status;
  final SavedWorkflowEntry? entry;
  final Map<String, Object?>? runArgs;
}

/// Thrown by a loader whose agent has no `workflows/forRun` (JSON-RPC -32601).
class MethodNotFoundException implements Exception {
  const MethodNotFoundException();
}

class WorkflowRunSavedResult {
  const WorkflowRunSavedResult({this.entry, this.runArgs});
  final SavedWorkflowEntry? entry;
  final Map<String, Object?>? runArgs;
}

String workflowRunSavedKey(
  String workspaceKey,
  String runId,
  List<WorkflowsForRunCandidate>? candidates,
) {
  final signature = (candidates ?? const <WorkflowsForRunCandidate>[])
      .map((c) => '${c.scope?.name ?? ''}:${c.name}')
      .join(',');
  return '$workspaceKey\u0000$runId\u0000$signature';
}

/// Cache for "which saved workflow does this run correspond to". The disk is
/// the only authority; any mutation invalidates everything. Cards in a
/// virtual list remount on every scroll, so a conclusion is asked for once.
class WorkflowRunSavedStore extends ChangeNotifier {
  int _generation = 0;
  final Map<String, WorkflowRunSavedState> _byKey = {};
  final Map<String, Future<void>> _inFlight = {};

  int get generation => _generation;
  WorkflowRunSavedState? stateFor(String? key) =>
      key == null ? null : _byKey[key];

  Future<void> load(
      String key, Future<WorkflowRunSavedResult> Function() loader) {
    final current = _inFlight[key];
    if (current != null) return current;
    if (_byKey.containsKey(key)) return Future.value();
    _byKey[key] = WorkflowRunSavedState(WorkflowRunSavedStatus.loading,
        entry: _byKey[key]?.entry, runArgs: _byKey[key]?.runArgs);
    notifyListeners();
    final issuedAt = _generation;
    late final Future<void> request;
    request = Future<WorkflowRunSavedResult>.sync(loader).then((result) {
      if (_generation != issuedAt) return;
      _byKey[key] = WorkflowRunSavedState(WorkflowRunSavedStatus.ready,
          entry: result.entry, runArgs: result.runArgs);
      notifyListeners();
    }).catchError((Object error) {
      if (_generation != issuedAt) return;
      final unsupported = error is MethodNotFoundException;
      _byKey[key] = WorkflowRunSavedState(unsupported
          ? WorkflowRunSavedStatus.unsupported
          : WorkflowRunSavedStatus.error);
      notifyListeners();
    }).whenComplete(() {
      if (identical(_inFlight[key], request)) _inFlight.remove(key);
    });
    _inFlight[key] = request;
    return request;
  }

  /// A write just landed: this card flips at once (keeping looked-up args),
  /// every other card re-queries.
  void applySaved(String key, SavedWorkflowEntry entry) {
    _inFlight.clear();
    final prev = _byKey[key];
    _generation++;
    _byKey
      ..clear()
      ..[key] = WorkflowRunSavedState(WorkflowRunSavedStatus.ready,
          entry: entry, runArgs: prev?.runArgs);
    notifyListeners();
  }

  void invalidate() {
    _inFlight.clear();
    _generation++;
    _byKey.clear();
    notifyListeners();
  }

  void reset() {
    _inFlight.clear();
    _generation = 0;
    _byKey.clear();
    notifyListeners();
  }
}
