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
}
