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

  test('resume keeps the tool output as its body, and has none without it', () {
    final withBody = reg.build(
        row('ResumeWorkflowRun', 'success',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'},
            output: 'resumed from step 4'),
        ctx);
    expect(withBody.bodyText, 'resumed from step 4');
    final bare = reg.build(
        row('ResumeWorkflowRun', 'success',
            display: {'kind': 'resume_workflow_run', 'runId': 'run_42'}),
        ctx);
    expect(bare.bodyKind, BodyKind.none);
    expect(bare.canToggle, isFalse);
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
    // The envelope says seven and the display lists two: the chip follows the
    // list the card drew, so it cannot disagree with the rows under it.
    expect(s.kindDetail, '2');
  });

  test('models with no display has no count, and does not scrape the envelope',
      () {
    final s = reg.build(
        row('ListModels', 'success', output: '<models count="7">\np/m\n</models>'),
        ctx);
    expect(s.kindDetail, isNull);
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
    expect(s.kindDetail, '3');
  });
}
