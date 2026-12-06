// Three run-family cards now read the display the row actually receives.
//
// Each row here is built from the wire's JSON, so the assertions run through
// ToolDisplay.decode. Before the decode fix none of these rows had a display at
// all, and the cards fell back to the tool's prose.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  ToolCallRow row(String tool, String status,
          {Map<String, Object?>? display,
          Map<String, Object?> input = const {},
          String? output}) =>
      ToolCallRow.fromJson({
        'toolCallId': 't1',
        'toolName': tool,
        'status': status,
        'input': input,
        if (output != null || display != null)
          'output': {
            if (output != null) 'text': output,
            if (display != null) 'display': display,
          },
      });

  test('resume draws the run id from the display, in mono', () {
    final s = reg.build(
        row('ResumeWorkflowRun', 'success',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'}),
        ctx);
    expect(s.primaryText, 'run_42');
    expect(s.primaryMono, isTrue);
  });

  // One test per state: in flight and done are different claims about what the
  // agent is doing, and separate tests identify which claim failed.
  test('a resume in flight says it is resuming', () {
    final running = reg.build(
        row('ResumeWorkflowRun', 'running',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'}),
        ctx);
    expect(running.kindLabel, 'Resuming workflow run');
    expect(running.isRunning, isTrue);
  });

  test('a resume that returned says the run was resumed', () {
    final done = reg.build(
        row('ResumeWorkflowRun', 'success',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'}),
        ctx);
    expect(done.kindLabel, 'Workflow run resumed');
    expect(done.isRunning, isFalse);
  });

  test('a resume display says it runs in the background and explains what that means',
      () {
    final s = reg.build(
        row('ResumeWorkflowRun', 'success',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'},
            output: 'resumed from step 4'),
        ctx);
    expect(s.statusLabel, 'Running in background');
    expect(s.bodyKind, BodyKind.text);
    expect(s.bodyText, startsWith('The run continues under the same run ID'));
    // The tool's own sentence is not the body when the display is there: the
    // hint is, because that is the state the reference draws.
    expect(s.bodyText, isNot('resumed from step 4'));
  });

  test('resume without a display keeps the tool output as its body', () {
    final withBody =
        reg.build(row('ResumeWorkflowRun', 'success', output: 'resumed from step 4'), ctx);
    expect(withBody.bodyText, 'resumed from step 4');
    expect(withBody.bodyKind, BodyKind.code);
    expect(withBody.statusLabel, '');
    final bare = reg.build(row('ResumeWorkflowRun', 'success'), ctx);
    expect(bare.bodyKind, BodyKind.none);
    expect(bare.canToggle, isFalse);
  });

  test('models and saved workflows take the listing word while they run', () {
    expect(reg.build(row('ListModels', 'running'), ctx).kindLabel, 'Listing models');
    expect(reg.build(row('ListModels', 'success'), ctx).kindLabel, 'Available models');
    expect(reg.build(row('ListSavedWorkflows', 'running'), ctx).kindLabel,
        'Listing saved workflows');
    expect(reg.build(row('ListSavedWorkflows', 'success'), ctx).kindLabel,
        'Saved workflows');
  });

  test('the kind words are the reference\'s own in Arabic too', () {
    // A wrong Arabic word would pass a parity test that only checks the key sets,
    // so these pin the sentences the catalog carries, not the presence of a key.
    final arCtx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar'));
    final resume = reg.build(
        row('ResumeWorkflowRun', 'running',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'}),
        arCtx);
    expect(resume.kindLabel, 'جارٍ استئناف تشغيل مسار العمل');
    expect(reg.build(row('ListModels', 'success'), arCtx).kindLabel, 'النماذج المتاحة');
    expect(reg.build(row('ListSavedWorkflows', 'running'), arCtx).kindLabel, 'جارٍ سرد مسارات العمل المحفوظة');
  });

  test('models counts the display list, not the tool envelope', () {
    final s = reg.build(
        row('ListModels', 'success',
            display: {
              'kind': 'list_models',
              'current': 'gpt-x',
              'models': [
                {'id': 'a', 'providerId': 'p', 'modelId': 'm'},
                {'id': 'b', 'providerId': 'p', 'modelId': 'n'},
              ],
              'truncated': false,
            },
            output: '<models count="7">\np/m\np/n\n</models>'),
        ctx);
    // The envelope says seven and the display lists two: the count follows the
    // list the card drew, so it cannot disagree with the rows under it.
    // Deliberate departure (2026-12-06): the count moved from the detail chip
    // to the summary line, where list-models.tsx draws it as primaryText.
    expect(s.kindDetail, isNull);
    expect(s.primaryText, '2 models');
  });

  test('models with no display has no count, and does not scrape the envelope',
      () {
    final s = reg.build(
        row('ListModels', 'success', output: '<models count="7">\np/m\n</models>'),
        ctx);
    expect(s.kindDetail, isNull);
    expect(s.primaryText, '', reason: 'no display, no count to claim');
  });

  test('saved workflows counts the display list', () {
    final s = reg.build(
        row('ListSavedWorkflows', 'success',
            display: {
              'kind': 'saved_workflow_list',
              'workflows': [
                {'name': 'deploy', 'scope': 'workspace', 'path': '/w/deploy.md', 'argNames': []},
                {'name': 'audit', 'scope': 'project', 'path': '/w/audit.md', 'argNames': []},
                {'name': 'nightly', 'scope': 'project', 'path': '/w/n.md', 'argNames': []},
              ],
              'invalid': [],
              'truncated': false,
            },
            output: '- deploy (workspace): ...'),
        ctx);
    // Deliberate departure (2026-12-06): the count moved from the detail chip to
    // the summary line, where list-saved-workflows-presentation.tsx draws it.
    expect(s.kindDetail, isNull);
    expect(s.primaryText, '3 workflows');
  });
}
