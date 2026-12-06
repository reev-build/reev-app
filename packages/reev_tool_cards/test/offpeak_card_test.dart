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
    // Deliberate departure (2026-12-06): the card needs the task id it draws, so
    // this fixture carries one. A payload with no id is not a card at all - see
    // the no-id case below - which is the reference's own rule.
    final s = reg.build(
        row(ToolRowStatus.success,
            output: '{"task":{"offPeakTaskId":"op_ar","name":"تقرير"}}'),
        const ToolContext(l10n: ToolStrings('ar')));
    expect((s.bodyData[2] as String), 'الانتقال إلى مهام وقت الخمول');
  });

  test('family is not unknown', () {
    expect(familyOf('OffPeakCreate'), ToolFamily.offPeak);
  });

  test('a payload with no task id is a row, not a card', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            output: '{"task":{"name":"nightly digest","queuePosition":3}}'),
        en);
    expect(s.rowless, false,
        reason: 'a card that cannot open its task is worse than the row');
    expect(s.bodyKind, BodyKind.none);
  });

  test('a queue position of zero is not a place in the queue', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            output: '{"task":{"offPeakTaskId":"op_3","queuePosition":0}}'),
        en);
    expect((s.bodyData[1] as String),
        'Queued for idle-time compute · Runs in this session');
  });

  test('the title wins over the older name field', () {
    final s = reg.build(
        row(ToolRowStatus.success,
            output:
                '{"task":{"offPeakTaskId":"op_4","title":"from title","name":"from name"}}'),
        en);
    expect((s.bodyData[0] as String), 'from title');
  });
}
