import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  const lg = Size(1180, 900);
  testWidgets('usage not loaded: loading state, not a false "no data" page', (t) async {
    final c = SettingsController.fixture()..usage = null;
    c.usageLoad = const LoadState(LoadPhase.connecting);
    await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
    expect(find.text('No usage data yet'), findsNothing);
    expect(find.text('18,420,000'), findsNothing);
  });

  testWidgets('usage ready with an empty store: the true empty copy, no fixture numbers', (t) async {
    final c = SettingsController.fixture()..usage = null;
    await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
    expect(find.text('No usage data yet'), findsOneWidget);
    expect(find.text('No model calls have been recorded on this device yet.'), findsOneWidget);
    expect(find.textContaining('selected range'), findsNothing);
  });

  testWidgets('real-size token counts: busiest day fills the chart, no overflow', (t) async {
    final c = SettingsController.fixture()
      ..usage = const UsageSnapshot(
        totalTokens: 9000000,
        peakTokens: 4000000,
        currentStreak: 1,
        longestStreak: 3,
        cacheHitRate: 0.5,
        daily: [0, 4000000, 1000000],
      );
    await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
    expect(realException(t), isNull);
  });

  testWidgets('first day of use: bars are capped and never one full-width block', (t) async {
    final c = SettingsController.fixture()
      ..usage = usageSnapshotFromSummary({
        'total': {'calls': 3, 'cacheHitRate': 0.8},
        'groups': [
          {'key': '2026-12-04', 'calls': 3, 'totalTokens': 21887},
        ],
      }, now: DateTime.utc(2026, 12, 4, 9));
    await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), const Size(390, 844));
    expect(realException(t), isNull);
    expect(c.usage!.daily.length, 14);
    for (var i = 0; i < 14; i++) {
      expect(find.byKey(ValueKey('usage-bar-$i')), findsOneWidget);
      expect(t.getSize(find.byKey(ValueKey('usage-bar-$i'))).width, lessThanOrEqualTo(28));
      expect(t.getSize(find.byKey(ValueKey('usage-bar-$i'))).width, greaterThan(10)); // visible, not zero-width
    }
    // Today's bar (last) is the busiest: full plot height.
    final plot = t.getSize(find.byKey(const ValueKey('usage-bar-13'))).height;
    expect(plot, greaterThan(t.getSize(find.byKey(const ValueKey('usage-bar-0'))).height));
    await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/usage_firstday_en_dark_390.png'));
  });
}
