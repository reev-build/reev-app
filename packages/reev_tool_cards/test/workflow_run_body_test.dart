// GetWorkflowRun's body is the run's own state, in the order the reference
// draws it (get-workflow-run.tsx: GetWorkflowRunBody): summary, error, result,
// one status line, the log tail while it is not completed, then the caveats.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  ToolCallRow row(String status, {Map<String, Object?>? display, String output = ''}) =>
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

  Map<String, Object?> run({
    required String status,
    String? summary,
    String? stopReason,
    int tokens = 0,
    String? result,
    bool truncated = false,
    List<Map<String, Object?>> logTail = const [],
    Map<String, Object?>? error,
  }) =>
      {
        'kind': 'get_workflow_run',
        'runId': 'run_7f3a',
        'label': 'nightly audit',
        'status': status,
        'usage': {'spentTokens': tokens},
        'actors': [],
        'logTail': logTail,
        if (summary != null) 'summary': summary,
        if (stopReason != null) 'stopReason': stopReason,
        if (result != null) 'result': result,
        if (truncated) 'truncated': true,
        if (error != null) 'error': error,
      };

  List<String> bodies(ToolCardSpec s) =>
      s.bodyData.cast<List<String>>().map((e) => e[1]).toList();

  test('the body is the run summary, its status line and its result', () {
    final s = reg.build(
        row('success',
            display: run(
                status: 'completed',
                summary: 'phase 2 of 4',
                stopReason: 'user',
                tokens: 1234,
                result: '{"a":1}',
                truncated: true)),
        ctx);
    final b = bodies(s);
    expect(b.first, 'phase 2 of 4',
        reason: 'the summary sentence is the card\'s lead, as in the reference');
    expect(b, contains('Completed \u00b7 by you \u00b7 1,234'),
        reason: 'status word, stop word and token spend on one line');
    expect(b.any((e) => e.contains('"a": 1')), isTrue,
        reason: 'the result is drawn, pretty-printed when it is JSON');
    expect(b.last, 'Showing the most recent runs only',
        reason: 'the truncated note is printed, not swallowed');
  });

  test('a run that is not completed draws its log tail', () {
    final s = reg.build(
        row('success',
            display: run(status: 'errored', logTail: [
              {'sequence': 1, 'message': 'step one'}
            ])),
        ctx);
    expect(bodies(s), contains('step one'),
        reason: 'the log tail is the run\'s progress while it is live');
  });

  test('a completed run does not draw the log tail', () {
    final s = reg.build(
        row('success',
            display: run(status: 'completed', result: 'done', logTail: [
              {'sequence': 1, 'message': 'step one'}
            ])),
        ctx);
    expect(bodies(s).contains('step one'), isFalse,
        reason: 'the reference drops the tail once the run is terminal');
  });

  test('a run error is drawn as its code and message, not the raw output', () {
    final s = reg.build(
        row('success',
            display: run(
                status: 'errored',
                error: {'code': 'E1', 'message': 'boom'})),
        ctx);
    final secs = s.bodyData.cast<List<String>>();
    final err = secs.firstWhere((e) => e[2] == 'error', orElse: () => []);
    expect(err.isEmpty ? null : err[1], 'E1: boom');
  });

  test('an unknown stop reason prints no word at all', () {
    final s = reg.build(
        row('success',
            display: run(status: 'completed', stopReason: 'cosmic-ray')),
        ctx);
    expect(bodies(s), contains('Completed'),
        reason: 'a raw enum is never printed as a word');
  });
}
