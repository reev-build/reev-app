import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/workflow_run_save.dart';

void main() {
  test('name rules mirror the agent', () {
    expect(isValidSavedWorkflowNameText('pr-review_1.2'), isTrue);
    expect(isValidSavedWorkflowNameText(''), isFalse);
    expect(isValidSavedWorkflowNameText('..'), isFalse);
    expect(isValidSavedWorkflowNameText('a b'), isFalse);
    expect(isValidSavedWorkflowNameText('x' * 65), isFalse);
    expect(isValidSavedWorkflowNameText('x' * 64), isTrue);
    expect(isValidSavedWorkflowNameText('مراجعة'), isFalse);
  });

  test('draft prefill: name only when the run name is a valid file name', () {
    final a = initialWorkflowSaveDraft(runName: ' review ');
    expect(a.name, 'review');
    expect(a.description, 'review');
    final b = initialWorkflowSaveDraft(runName: 'PR layered review');
    expect(b.name, '');
    expect(b.description, 'PR layered review');
    expect(b.scope, SavedWorkflowScope.project);
  });

  test('path preview', () {
    expect(savedWorkflowPathPreview(SavedWorkflowScope.project, 'a'), '.zcode/workflows/a.dwf.ts');
    expect(savedWorkflowPathPreview(SavedWorkflowScope.global, 'a'), '~/.zcode/workflows/a.dwf.ts');
  });

  test('lead message carries distill, fields and run_id', () {
    final m = buildWorkflowSaveRequestPrompt(
        locale: 'ar', runId: 'r1', runName: 'Review', name: 'rev',
        scope: SavedWorkflowScope.global, description: 'desc');
    final lines = m.split('\n');
    expect(lines.length, 6);
    expect(lines.first, contains('("Review")'));
    expect(lines.first, contains('global workflow'));
    expect(lines[3], contains('`rev`'));
    expect(lines[4], contains('desc'));
    expect(lines.last, contains('run_id: "r1"'));
    final bare = buildWorkflowSaveRequestPrompt(
        locale: 'en', runId: 'r1', name: '', scope: SavedWorkflowScope.project, description: '');
    expect(bare.split("\n").length, 5);
    expect(bare, contains('Pick the name yourself'));
  });

  test('saved store: dedupes, caches, unsupported vs error, stale answers dropped', () async {
    final s = WorkflowRunSavedStore();
    var calls = 0;
    Future<WorkflowRunSavedResult> ok() async {
      calls++;
      return const WorkflowRunSavedResult(
          entry: SavedWorkflowEntry(name: 'n', scope: SavedWorkflowScope.project),
          runArgs: {'a': 1});
    }
    final k = workflowRunSavedKey('ws', 'r', const [WorkflowsForRunCandidate(name: 'n')]);
    await Future.wait([s.load(k, ok), s.load(k, ok)]);
    await s.load(k, ok);
    expect(calls, 1);
    expect(s.stateFor(k)!.status, WorkflowRunSavedStatus.ready);
    expect(s.stateFor(k)!.entry!.name, 'n');

    await s.load('u', () => throw const MethodNotFoundException());
    expect(s.stateFor('u')!.status, WorkflowRunSavedStatus.unsupported);
    await s.load('e', () => throw StateError('x'));
    expect(s.stateFor('e')!.status, WorkflowRunSavedStatus.error);

    // invalidate during flight: the late answer is dropped
    final late = Future<WorkflowRunSavedResult>.delayed(
        const Duration(milliseconds: 5), () => const WorkflowRunSavedResult(
            entry: SavedWorkflowEntry(name: 'old', scope: SavedWorkflowScope.project)));
    final f = s.load('z', () => late);
    s.invalidate();
    await f;
    expect(s.stateFor('z'), isNull);

    // applySaved flips this card, keeps args, clears the rest
    await s.load(k, ok);
    s.applySaved(k, const SavedWorkflowEntry(name: 'new', scope: SavedWorkflowScope.global));
    expect(s.stateFor(k)!.entry!.name, 'new');
    expect(s.stateFor('u'), isNull);
    expect(s.generation, greaterThan(0));
  });
}
