import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  group('formatWorkingDurationLabel', () {
    // The reference's running form (workDuration.ts:82-93 @82a618d4): whole
    // seconds, so a 3.4s turn reads "3s" and never "3.4s".
    test('whole seconds, never tenths', () {
      expect(formatWorkingDurationLabel(0), '0s');
      expect(formatWorkingDurationLabel(1234), '1s');
      expect(formatWorkingDurationLabel(3400), '3s');
      expect(formatWorkingDurationLabel(59940), '59s');
    });
    test('minutes carry whole seconds and drop the hour at zero', () {
      expect(formatWorkingDurationLabel(60000), '1m 0s');
      expect(formatWorkingDurationLabel(75000), '1m 15s');
      expect(formatWorkingDurationLabel(3599900), '59m 59s');
    });
    test('hours print all three parts', () {
      expect(formatWorkingDurationLabel(3843000), '1h 4m 3s');
      expect(formatWorkingDurationLabel(3600000), '1h 0m 0s');
    });
    test('a negative anchor clamps to zero', () {
      expect(formatWorkingDurationLabel(-500), '0s');
    });
    test('the unit words are the caller\'s, not Latin constants', () {
      expect(
        formatWorkingDurationLabel(3843000,
            hourUnit: 'س', minuteUnit: 'د', secondUnit: 'ث'),
        '1س 4د 3ث',
        reason: 'Arabic hugs its unit letters, like the reference',
      );
      expect(
        formatWorkingDurationLabel(75000,
            hourUnit: 'ч', minuteUnit: 'мин', secondUnit: 'с', separator: ' '),
        '1 мин 15 с',
        reason: 'the reference spaces Russian units (workDuration.ts:66-76)',
      );
    });
    test('the separator follows the locale the reference spaces', () {
      expect(durationUnitSeparator('ru-RU'), ' ');
      expect(durationUnitSeparator('zh-CN'), ' ');
      expect(durationUnitSeparator('ar'), '');
      expect(durationUnitSeparator('en'), '');
    });
  });

  testWidgets('nine dots, the label, and a duration in whole seconds',
      (t) async {
    // Pinned clock: widget tests do not advance wall time, and the live
    // duration is anchored on a real instant.
    final t0 = DateTime(2026, 1, 1, 12);
    var now = t0.add(const Duration(seconds: 2));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: ReevWorkingIndicator(since: t0, clock: () => now),
      ),
    ));
    expect(find.text('Working'), findsOneWidget);
    final dots = find.byWidgetPredicate((w) =>
        w is Container &&
        w.constraints?.maxWidth == 4 &&
        w.decoration is BoxDecoration &&
        (w.decoration! as BoxDecoration).borderRadius ==
            BorderRadius.circular(1.5));
    expect(dots, findsNWidgets(9));
    expect(find.text('2s'), findsOneWidget);
    // 2.6s: the reference floors, so the label still says 2 and never a tenth.
    now = t0.add(const Duration(milliseconds: 2600));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('2s'), findsOneWidget);
    expect(find.textContaining(RegExp(r'^\d+\.\d+s$')), findsNothing,
        reason: 'the running duration must not print tenths');
    now = t0.add(const Duration(milliseconds: 3400));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('3s'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('the live duration wears the localized unit it is given',
      (t) async {
    final t0 = DateTime(2026, 1, 1, 12);
    final now = t0.add(const Duration(seconds: 2));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: ReevWorkingIndicator(
          label: 'جارٍ العمل',
          since: t0,
          clock: () => now,
          secondUnit: 'ث',
          minuteUnit: 'د',
          hourUnit: 'س',
        ),
      ),
    ));
    expect(find.text('2ث'), findsOneWidget);
  });

  testWidgets('reduced motion holds still and shows the label plainly',
      (t) async {
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: const Scaffold(body: ReevWorkingIndicator()),
    ));
    expect(find.text('Working'), findsOneWidget);
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
  });
}
