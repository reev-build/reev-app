import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  const en = ToolContext(l10n: ToolStrings('en'));
  final reg = ToolRendererRegistry();

  ToolCallRow row(ToolRowStatus status, {Object? input, String? output}) =>
      ToolCallRow(
          toolCallId: 't1',
          toolName: 'AskUserQuestion',
          status: status,
          input: input,
          outputText: output);

  final one = {
    'questions': [
      {
        'question': 'Which library should we use?',
        'header': 'Library',
        'options': [
          {'label': 'chrono', 'description': 'chrono'},
          {'label': 'time', 'description': 'time'},
        ],
      }
    ]
  };

  test('running: asking label, question block, no answer yet', () {
    final s = reg.build(row(ToolRowStatus.running, input: one), en);
    expect(s.kindLabel, 'Asking questions');
    expect(s.primaryText, '');
    expect(s.secondaryText, '1 question');
    expect(s.bodyData, [
      ['Which library should we use?', 'No answer provided', 'subtle']
    ]);
  });

  test('done: asked label and the answer under the question', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            input: one,
            output: '{"answers":{"Which library should we use?":"chrono"}}'),
        en);
    expect(s.kindLabel, 'Asked');
    expect(s.bodyData, [
      ['Which library should we use?', 'chrono', 'subtle']
    ]);
  });

  test('empty answers map: continued automatically', () {
    final s = reg.build(
        row(ToolRowStatus.success, input: one, output: '{"answers":{}}'), en);
    expect(s.bodyData, [
      [
        'Which library should we use?',
        'No answer; continued automatically',
        'subtle'
      ]
    ]);
  });

  test('several questions: count and one block each', () {
    final two = {
      'questions': [
        {'question': 'First?', 'header': 'A', 'options': []},
        {'question': 'Second?', 'header': 'B', 'options': []},
      ]
    };
    final s = reg.build(
        row(ToolRowStatus.success,
            input: two,
            output: '{"answers":{"First?":["a","b"],"Second?":"c"}}'),
        en);
    expect(s.secondaryText, '2 questions');
    expect(s.bodyData, [
      ['First?', 'a, b', 'subtle'],
      ['Second?', 'c', 'subtle'],
    ]);
  });

  test('arabic', () {
    final s = reg.build(row(ToolRowStatus.running, input: one),
        const ToolContext(l10n: ToolStrings('ar')));
    expect(s.kindLabel, 'جارٍ طرح الأسئلة');
    expect(s.secondaryText, 'سؤال واحد');
  });

  test('not the fallback card any more', () {
    expect(familyOf('AskUserQuestion'), ToolFamily.ask);
  });
}
