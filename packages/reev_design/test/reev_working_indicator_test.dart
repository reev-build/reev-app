import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  group('formatWorkingDurationLabel', () {
    test('tenths under a minute, like the reference', () {
      expect(formatWorkingDurationLabel(0), '0.0s');
      expect(formatWorkingDurationLabel(1234), '1.2s');
      expect(formatWorkingDurationLabel(59940), '59.9s');
    });
    test('minutes keep one decimal of seconds', () {
      expect(formatWorkingDurationLabel(60000), '1m 0.0s');
      expect(formatWorkingDurationLabel(75000), '1m 15.0s');
      expect(formatWorkingDurationLabel(3599900), '59m 59.9s');
    });
    test('hours drop the decimal', () {
      expect(formatWorkingDurationLabel(3843000), '1h 4m 3s');
    });
    test('a negative anchor clamps to zero', () {
      expect(formatWorkingDurationLabel(-500), '0.0s');
    });
  });

  testWidgets('nine dots, the label, and a duration that ticks in tenths',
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
    expect(find.text('2.0s'), findsOneWidget);
    now = t0.add(const Duration(milliseconds: 2600));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('2.0s'), findsNothing);
    expect(find.textContaining(RegExp(r'^\d+\.\d+s$')), findsOneWidget,
        reason: 'duration must tick in tenths while running');
    expect(t.takeException(), isNull);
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
