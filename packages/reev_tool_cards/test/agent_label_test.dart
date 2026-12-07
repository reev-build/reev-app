// The Agent card's two labels, in the reference's precedence
// (agentHelpers.ts getAgentPrimaryText / getAgentKindLabel): what the row says
// and what the agent is called.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

ToolContext ctx() => const ToolContext(workspacePath: '/ws');

ToolCallRow row({
  String status = 'success',
  Map<String, Object?>? input,
  String? outputText,
  String? inputText,
}) =>
    ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 't1',
      'toolName': 'Agent',
      'status': status,
      if (input != null) 'input': input,
      if (inputText != null) 'inputText': inputText,
      if (outputText != null) 'output': {'text': outputText},
    });

void main() {
  final reg = ToolRendererRegistry();

  test('a nickname names the row and the agent', () {
    final s = reg.build(
        row(input: {'nickname': 'scout', 'description': 'Explore', 'subagent_type': 'Explore'}),
        ctx());
    expect(s.primaryText, 'scout');
    expect(s.kindDetail, 'scout');
  });

  test('description is the row, subagent_type the agent', () {
    final s = reg.build(
        row(input: {'description': 'Explore the repo', 'subagent_type': 'Explore'}), ctx());
    expect(s.primaryText, 'Explore the repo');
    expect(s.kindDetail, 'Explore');
  });

  test('agent_type answers when subagent_type does not', () {
    final s = reg.build(row(input: {'description': 'd', 'agent_type': 'general'}), ctx());
    expect(s.kindDetail, 'general');
  });

  test('the result can supply both when the input names neither', () {
    final s = reg.build(
        row(
          input: {'prompt': 'p'},
          outputText: '{"description":"Summarised the tree","agentType":"Explore"}',
        ),
        ctx());
    expect(s.primaryText, 'Summarised the tree');
    expect(s.kindDetail, 'Explore');
  });

  test('an unparsable result is simply absent, not an error', () {
    final s = reg.build(
        row(input: {'description': 'Explore'}, outputText: 'not json at all'), ctx());
    expect(s.primaryText, 'Explore');
    expect(s.kindDetail, 'general-purpose');
  });

  test('a complete row with no name says general-purpose; a streaming one says nothing', () {
    final done = reg.build(row(input: {'prompt': 'p'}), ctx());
    expect(done.kindDetail, 'general-purpose');
    // No description either: the reference's own fallback term, never blank.
    expect(done.primaryText, 'SubAgent');
    final streaming =
        reg.build(row(status: 'inputStreaming', inputText: '{"description":"Expl'), ctx());
    expect(streaming.kindDetail, isNull);
    // The name is still arriving, so the row marks it as a prefix rather than
    // drawing half a name as the whole one.
    expect(streaming.primaryText, 'Expl…');
  });
}
