import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

void main() {
  const en = ToolContext(l10n: ToolStrings('en'));
  final reg = ToolRendererRegistry();

  ToolCallRow row(ToolRowStatus st, {String? output, String? error}) =>
      ToolCallRow(
          toolCallId: 't1',
          toolName: 'OffPeakCreate',
          status: st,
          input: {'prompt': 'digest the inbox'},
          outputText: output,
          errorMessage: error);

  test('card replaces the row and carries the queue position', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            output:
                '{"task":{"offPeakTaskId":"op_1","name":"nightly digest","queuePosition":3},"message":"Created idle-time task op_1 (#3 in queue)."}'),
        en);
    expect(s.rowless, true);
    expect(s.bodyKind, BodyKind.offpeak);
    expect(s.bodyData, [
      'nightly digest',
      '#3 in queue · Runs in this session',
      'Go to idle-time tasks',
    ]);
  });

  test('no title falls back to Idle-time task', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            output: '{"task":{"offPeakTaskId":"op_2"}}'),
        en);
    expect((s.bodyData[0] as String), 'Idle-time task');
    expect((s.bodyData[1] as String),
        'Queued for idle-time compute · Runs in this session');
  });

  test('failure is a row, not a card, so the error stays visible', () {
    final s = reg.build(
        row(ToolRowStatus.error, output: 'boom', error: 'offpeak_disabled'),
        en);
    expect(s.rowless, false);
    expect(s.bodyKind, BodyKind.code);
    expect(s.errorText, 'offpeak_disabled');
  });

  test('arabic', () {
    final s = reg.build(
        row(ToolRowStatus.success, output: '{"task":{"name":"تقرير"}}'),
        const ToolContext(l10n: ToolStrings('ar')));
    expect((s.bodyData[2] as String), 'الانتقال إلى مهام وقت الخمول');
  });

  test('family is not unknown', () {
    expect(familyOf('OffPeakCreate'), ToolFamily.offPeak);
  });
}
