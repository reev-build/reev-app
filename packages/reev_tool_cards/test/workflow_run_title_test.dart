import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));
  final ar = ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar'));

  ToolCallRow row(String status,
          {Map<String, Object?>? display, String output = ''}) =>
      ToolCallRow.fromJson({
        'toolCallId': 'g1',
        'toolName': 'GetWorkflowRun',
        'status': status,
        'input': {'run_id': 'run_7f3a'},
        'output': {
          'text': output,
          if (display != null) 'display': display,
        },
      });

  Map<String, Object?> run({String? label, String? summary}) => {
        'kind': 'get_workflow_run',
        'runId': 'run_7f3a',
        if (label != null) 'label': label,
        'status': 'running',
        'usage': {},
        'actors': [],
        'logTail': [],
        if (summary != null) 'summary': summary,
      };

  test('the title is the run label and its summary, the way the reference draws it',
      () {
    final s = reg.build(
        row('success', display: run(label: 'nightly audit', summary: 'phase 2 of 4')),
        ctx);
    expect(s.kindLabel, 'Workflow status');
    expect(s.primaryText, '· nightly audit · phase 2 of 4');
  });

  test('a run with no label takes the reference fallback name', () {
    final s = reg.build(row('success', display: run(summary: 'phase 2 of 4')), ctx);
    expect(s.primaryText, '· Workflow script · phase 2 of 4');
  });

  test('a run with no summary shows the name and no tail', () {
    final s = reg.build(row('success', display: run(label: 'nightly audit')), ctx);
    expect(s.primaryText, '· nightly audit');
  });

  test('while the call is in flight the row says it is checking and shows no name',
      () {
    final s = reg.build(row('running'), ctx);
    expect(s.kindLabel, 'Checking workflow status');
    expect(s.primaryText, isEmpty);
  });

  test('with no display the row keeps the run id from its input', () {
    final s = reg.build(row('success'), ctx);
    expect(s.kindLabel, 'Workflow runs');
    expect(s.primaryText, 'run_7f3a');
  });

  test('a failed query keeps the failure badge and does not draw a stale display',
      () {
    final s = reg.build(
        row('error',
            display: run(label: 'nightly audit', summary: 'phase 2 of 4'),
            output: 'run not found'),
        ctx);
    expect(s.kindLabel, 'Workflow runs');
    expect(s.primaryText, 'run_7f3a');
    expect(s.showFailureStatus, isTrue);
    // Deliberate departure (2026-12-06): the run card's body is now the run's
    // own state, drawn as sections the way get-workflow-run.tsx draws it, so
    // the failed row's text lives in the single error section instead of
    // bodyText. What the row says did not change.
    expect(s.bodyText, isNull);
    expect(s.bodyData.cast<List<String>>().single[1], 'run not found');
  });

  test('arabic', () {
    final s = reg.build(
        row('success', display: run(label: 'تدقيق ليلي', summary: 'المرحلة ٢ من ٤')),
        ar);
    expect(s.kindLabel, 'حالة مسار العمل');
    expect(s.primaryText, '· تدقيق ليلي · المرحلة ٢ من ٤');
  });
}
