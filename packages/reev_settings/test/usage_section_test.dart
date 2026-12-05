import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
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

  group('host-backed page', () {
    final now = DateTime.utc(2026, 12, 4, 9);
    UsageSnapshot rich() => usageSnapshotFromSummary({
      'total': {'calls': 42, 'cacheHitRate': 0.6, 'costUsd': 2.5, 'costEstimated': true},
      'groups': [
        {'key': '2026-12-03', 'calls': 20, 'totalTokens': 2000, 'costUsd': 1.0},
        {'key': '2026-12-04', 'calls': 22, 'totalTokens': 3000, 'costUsd': 1.5},
      ],
      'topSessions': [
        {'sessionId': 'sess-aaaa', 'calls': 9, 'totalTokens': 1800, 'costUsd': 1.75,
         'why': ['low cache hit rate', 'retry or error loops']},
        {'sessionId': 'sess-bbbb', 'calls': 4, 'totalTokens': 900, 'costUsd': 0.5, 'why': []},
      ],
    }, modelSummary: {
      'groups': [
        {'key': 'anthropic/claude-sonnet-4', 'calls': 30, 'totalTokens': 3000,
         'inputTokens': 1000, 'outputTokens': 1500, 'cacheReadTokens': 500},
        {'key': 'local/llama-3', 'calls': 12, 'totalTokens': 2000,
         'inputTokens': 1500, 'outputTokens': 500, 'cacheReadTokens': 0},
      ],
    }, now: now)!;

    testWidgets('the fields the store cannot answer are dashes, not zeros or counts', (t) async {
      final c = SettingsController.fixture()..usage = rich();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      for (final k in [
        'usage-longest-session',
        'usage-sessions',
        'usage-messages',
        'usage-peak-hour',
      ]) {
        expect(t.widget<Text>(find.byKey(ValueKey(k))).data, '--', reason: k);
      }
      // Real figures still render from the same snapshot.
      expect(t.widget<Text>(find.byKey(const ValueKey('usage-total-tokens'))).data, '5,000');
      // Nothing anywhere claims a session total: the store sends only a top five.
      expect(find.text('5'), findsNothing);
      expect(find.textContaining('Sessions: 5'), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('model shares come from the store, largest first, with a favourite line', (t) async {
      final c = SettingsController.fixture()..usage = rich();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(find.byKey(const ValueKey('usage-model-card')), findsOneWidget);
      expect(find.byKey(const ValueKey('usage-model-row-0')), findsOneWidget);
      expect(find.byKey(const ValueKey('usage-model-row-1')), findsOneWidget);
      expect(find.textContaining('claude-sonnet-4'), findsWidgets);
      expect(find.byKey(const ValueKey('usage-favorite-model')), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('the top sessions keep the store reasons, translated', (t) async {
      final c = SettingsController.fixture()..usage = rich();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      final l = ReevL10n.of(t.element(find.byType(SettingsPage)));
      expect(find.byKey(const ValueKey('usage-top-sessions-card')), findsOneWidget);
      expect(find.text('sess-aaaa'), findsOneWidget);
      expect(find.text(l.settingsUsageWhyLowCacheHit), findsOneWidget);
      expect(find.text(l.settingsUsageWhyRetryLoops), findsOneWidget);
      expect(find.text('\$1.75'), findsOneWidget);
    });

    testWidgets('the page says its totals are session-derived and states the retention window', (t) async {
      final c = SettingsController.fixture()..usage = rich();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      final l = ReevL10n.of(t.element(find.byType(SettingsPage)));
      expect(find.text(l.settingsUsageSectionDescription), findsOneWidget);
      expect(find.byKey(const ValueKey('usage-retention-note')), findsOneWidget);
    });

    testWidgets('the range tabs scope the chart: 7 days shows 7 bars', (t) async {
      final c = SettingsController.fixture()..usage = rich();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      final l = ReevL10n.of(t.element(find.byType(SettingsPage)));
      await t.tap(find.text(l.settingsUsageRange7d));
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('usage-bar-0')), findsOneWidget);
      expect(find.byKey(const ValueKey('usage-bar-6')), findsOneWidget);
      expect(find.byKey(const ValueKey('usage-bar-7')), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('Arabic 390: the new page lays out with no overflow', (t) async {
      final c = SettingsController.fixture()..usage = rich();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c, rtl: true), const Size(390, 844));
      expect(realException(t), isNull);
    });
  });
}
