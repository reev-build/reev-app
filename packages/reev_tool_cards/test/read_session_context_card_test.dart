// ReadSessionContext answers two questions: what was asked, and what came back
// (read-session-context.tsx: ReadSessionContextToolCallBlock). The summary line
// carries the query with the session id beside it, and the body is a Query
// section and a Result section.
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  final reg = ToolRendererRegistry();
  final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));

  ToolCallRow row(String status,
          {Map<String, Object?> input = const {'query': 'deploy', 'sessionId': 's1'},
          String output = 'the worker deploys with the release script'}) =>
      ToolCallRow.fromJson({
        'toolCallId': 'c1',
        'toolName': 'ReadSessionContext',
        'status': status,
        'input': input,
        'output': {'text': output},
      });

  List<List<String>> sections(ToolCardSpec s) => s.bodyData.cast<List<String>>();

  test('the query is the summary line, the session id sits beside it', () {
    final s = reg.build(row('success'), ctx);
    expect(s.primaryText, 'deploy');
    expect(s.secondaryText, 's1');
  });

  test('the body is the query section, then the result section', () {
    final s = reg.build(row('success'), ctx);
    final secs = sections(s);
    expect(secs.first, ['Query', 'deploy', 'prose']);
    expect(secs.last, [
      'Result',
      'the worker deploys with the release script',
      'prose',
    ]);
  });

  test('a call with no query still says what the card is', () {
    final s = reg.build(
        row('success',
            input: const {'sessionId': 's1'}, output: 'something came back'),
        ctx);
    expect(s.primaryText, 'Read session context',
        reason: 'the catalog\'s title word, not an empty summary line');
    expect(sections(s).map((e) => e[0]), ['Result']);
  });

  test('an empty result says so instead of drawing a blank panel', () {
    final s = reg.build(row('success', output: ''), ctx);
    expect(sections(s).last[1], 'No context returned.');
  });

  test('a failed call puts the error where the result would be', () {
    final r = ToolCallRow.fromJson({
      'toolCallId': 'c2',
      'toolName': 'ReadSessionContext',
      'status': 'error',
      'input': const {'query': 'deploy'},
      'output': {'text': ''},
      'error': {'message': 'session history is unreadable'},
    });
    final s = reg.build(r, ctx);
    expect(sections(s).last[1], 'session history is unreadable');
    expect(s.showFailureStatus, isTrue);
  });

  test('the session id falls back to the envelope when the input has none', () {
    final out = jsonEncode({'status': 'success', 'sessionId': 's9', 'content': 'x'});
    final s = reg.build(
        row('success', input: const {'query': 'q'}, output: out), ctx);
    expect(s.secondaryText, 's9');
  });

  test('the kind word follows the call', () {
    expect(reg.build(row('running'), ctx).kindLabel, 'Reading context');
    expect(reg.build(row('success'), ctx).kindLabel, 'Session context');
  });

  test('the tool\'s own strategy word stays off the row', () {
    final s = reg.build(
        row('success',
            input: const {'query': 'deploy', 'sessionId': 's1', 'strategy': 'topic'}),
        ctx);
    expect(s.secondaryText, 's1',
        reason: 'the reference prints the session id there, never the strategy');
  });
}
