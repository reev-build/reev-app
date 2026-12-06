// ResumeWorkflowRun's card, in the state this side has: no run projection to
// join, so the reference's collapsed form (resume-workflow-run.tsx): the run id
// on the summary line, the running-in-background word while the display says a
// run exists, and the hint - or the tool's own text when there is no display.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  ToolCallRow row(String status,
          {Map<String, Object?>? display,
          Map<String, Object?> input = const {'run_id': 'run_7f3a'},
          String output = '',
          String? error}) =>
      ToolCallRow.fromJson({
        'toolCallId': 'r1',
        'toolName': 'ResumeWorkflowRun',
        'status': status,
        'input': input,
        'output': {
          'text': output,
          if (display != null) 'display': display,
        },
        if (error != null) 'error': {'message': error},
      });

  test('a resumed run shows its id and says it is running in the background',
      () {
    final s = reg.build(
        row('success', display: {'kind': 'resume_workflow_run', 'runId': 'run_7f3a'}),
        ctx);
    expect(s.primaryText, 'run_7f3a');
    expect(s.statusLabel, 'Running in background');
    expect(s.showStatusLabel, isTrue,
        reason: 'the status word is the card\'s whole point in this state');
    expect(s.bodyText, contains('The run continues under the same run ID'));
  });

  test('a failed resume carries the error behind the badge', () {
    final s = reg.build(
        row('error',
            output: 'run is already finished',
            error: 'run is already finished'),
        ctx);
    expect(s.showFailureStatus, isTrue);
    expect(s.errorText, 'run is already finished',
        reason: 'a failure badge with nothing behind it says nothing');
    expect(s.showStatusLabel, isFalse,
        reason: 'the background word is only true when a run was actually joined');
  });

  test('no display: the tool\'s own text is the body, and no status word is claimed',
      () {
    final s = reg.build(
        row('success', output: 'resumed run_7f3a from step 3'),
        ctx);
    expect(s.statusLabel, '');
    expect(s.bodyText, 'resumed run_7f3a from step 3');
    expect(s.canToggle, isTrue);
  });

  test('the kind word follows the call', () {
    expect(reg.build(row('running'), ctx).kindLabel, 'Resuming workflow run');
    expect(reg.build(row('success'), ctx).kindLabel, 'Workflow run resumed');
  });
}
