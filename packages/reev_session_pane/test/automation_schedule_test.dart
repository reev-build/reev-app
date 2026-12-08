import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// The pane stores schedules as a 5-field cron expression, because that is what
/// the host scheduler keeps (`scheduler::normalize` -> {"cron","tzOffsetMin"}).
/// These pin both directions: a stored expression renders as a frequency, and a
/// frequency renders back to an expression the host accepts.
void main() {
  final en = ScreenStrings('en');

  test('the four simple crons reduce to their frequency', () {
    expect(AutomationSchedule.fromCron('0 * * * *').frequency,
        ScheduleFrequency.hourly);
    expect(AutomationSchedule.fromCron('0 9 * * *').frequency,
        ScheduleFrequency.daily);
    expect(AutomationSchedule.fromCron('0 9 * * 1-5').frequency,
        ScheduleFrequency.weekdays);
    final w = AutomationSchedule.fromCron('0 9 * * 3');
    expect(w.frequency, ScheduleFrequency.weekly);
    expect(w.weekday, DateTime.wednesday);
    expect(AutomationSchedule.fromCron('0 9 * * 0').weekday, DateTime.sunday);
  });

  test('monthly round-trips, and a time edit keeps the stored day', () {
    final m = AutomationSchedule.fromCron('0 9 1 * *');
    expect(m.frequency, ScheduleFrequency.monthly);
    expect(m.label(en), 'Monthly 09:00');
    expect(m.cron, '0 9 1 * *');

    // A stored day other than the 1st survives a time change, and the result is
    // still a monthly expression the host accepts.
    final d15 = AutomationSchedule.fromCron('30 8 15 * *');
    expect(d15.frequency, ScheduleFrequency.monthly);
    expect(d15.dayOfMonth, 15);
    final edited = AutomationSchedule(d15.frequency,
        hour: 10, minute: 30, cronExpr: d15.cronExpr);
    expect(edited.cron, '30 10 15 * *');
    expect(AutomationSchedule.fromCron(edited.cron).frequency,
        ScheduleFrequency.monthly);
    expect(edited.label(en), 'Monthly 15 10:30');
  });

  test('an expression that is not one of the five shapes degrades to custom', () {
    for (final bad in [
      'nonsense',
      '0 9 * *',
      '0 9 * * 1,3',
      '*/5 * * * *',
      '0 9 * 2 *',
    ]) {
      final s = AutomationSchedule.fromCron(bad);
      expect(s.frequency, ScheduleFrequency.custom, reason: bad);
      expect(s.cron, bad.trim(), reason: bad);
    }
    // The custom label carries the expression as its own bidi run, and the
    // FSI/PDI pair around it is the fix, not noise. Measured with
    // TextPainter.getBoxesForSelection on a single-line RTL paragraph, the bare
    // expression lays its boxes out as 1,3 | * | * | 9 | 0 (source order
    // reversed); isolated, it lays them out as 0 | 9 | * | * | 1,3. So the
    // marks are asserted literally here: a label that loses them is a
    // regression even though the characters read the same.
    const fsi = '\u2068';
    const pdi = '\u2069';
    final custom = AutomationSchedule.fromCron('0 9 * * 1,3').label(en);
    expect(custom, 'Custom ${fsi}0 9 * * 1,3$pdi');
    expect(custom.indexOf(fsi), 'Custom '.length,
        reason: 'the run must open right after the word, not mid-expression');
    expect(custom.indexOf(pdi), custom.length - 1,
        reason: 'the run must close after the last token, not mid-expression');
  });

  test('a schedule built from the picker renders the expression it sends', () {
    expect(const AutomationSchedule(ScheduleFrequency.hourly, minute: 5).cron,
        '5 * * * *');
    expect(
        const AutomationSchedule(ScheduleFrequency.daily, hour: 7, minute: 15)
            .cron,
        '15 7 * * *');
    expect(
        const AutomationSchedule(ScheduleFrequency.weekdays,
                hour: 7, minute: 15)
            .cron,
        '15 7 * * 1-5');
    expect(
        const AutomationSchedule(ScheduleFrequency.weekly,
                hour: 9, weekday: DateTime.friday)
            .cron,
        '0 9 * * 5');
    expect(const AutomationSchedule(ScheduleFrequency.monthly, hour: 9).cron,
        '0 9 1 * *');
    expect(
        const AutomationSchedule(ScheduleFrequency.custom,
                cronExpr: '0 9 * * 1,3')
            .cron,
        '0 9 * * 1,3');
  });

  test('every frequency the picker offers parses back to itself', () {
    for (final f in ScheduleFrequency.values) {
      final s = AutomationSchedule(f, hour: 6, minute: 45, cronExpr: '0 9 * * 1,3');
      final back = AutomationSchedule.fromCron(s.cron);
      expect(back.frequency, f, reason: '${f.name} -> ${s.cron}');
      expect(back.cron, s.cron, reason: '${f.name} -> ${s.cron}');
    }
  });

  test('a shape the picker cannot express selects nothing and names itself', () {
    final once = AutomationSchedule(null,
        other: {'runAt': DateTime(2026, 12, 7, 9).millisecondsSinceEpoch});
    expect(once.frequency, isNull);
    expect(once.cron, '', reason: 'nothing to send: the stored shape is kept');
    expect(once.label(en, now: DateTime(2026, 12, 6, 10)), startsWith('Once '));
    expect(AutomationSchedule(null, other: {'intervalMin': 30}).label(en),
        'Every 30 min');
  });

  // The branch a future schedule kind lands in: a stored shape this client has
  // never heard of must render as Custom rather than be guessed at.
  test('an unrecognised stored shape renders as custom, not as a guess', () {
    final s = AutomationSchedule(null, other: {'everyNthMoon': 2});
    expect(s.frequency, isNull);
    expect(s.cron, '');
    expect(s.label(en), 'Custom');
  });
}
