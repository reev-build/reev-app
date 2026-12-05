import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  const lg = Size(1180, 900);
  final now = DateTime.utc(2026, 12, 4, 9);
  // Catalog strings are read from the live ReevL10n, never retyped here.
  ReevL10n L(WidgetTester t) => ReevL10n.of(t.element(find.byType(SettingsPage)));

  group('cost mapping', () {
    test('sums costUsd over merged day rows, rollup included, raw wins on a duplicate key', () {
      final s = usageSnapshotFromSummary({
        'total': {'calls': 5, 'costEstimated': true, 'unpricedCalls': 2},
        'groups': [
          {'key': '2026-12-01', 'rollup': true, 'calls': 3, 'inputTokens': 10, 'costUsd': 0.5},
          {'key': '2026-12-04', 'rollup': true, 'calls': 1, 'inputTokens': 1, 'costUsd': 9.0},
          {'key': '2026-12-04', 'calls': 2, 'totalTokens': 20, 'costUsd': 1.25},
        ],
      }, now: now)!;
      expect(s.costUsd, closeTo(1.75, 1e-9));
      expect(s.costEstimated, isTrue);
      expect(s.unpricedCalls, 2);
    });

    test('no costUsd field anywhere: null, not a guessed zero', () {
      final s = usageSnapshotFromSummary({
        'total': {'calls': 1},
        'groups': [
          {'key': '2026-12-04', 'calls': 1, 'totalTokens': 5},
        ],
      }, now: now)!;
      expect(s.costUsd, isNull);
      expect(s.costEstimated, isFalse);
      expect(s.unpricedCalls, 0);
    });

    test('formatUsd', () {
      expect(formatUsd(0), '\$0.00');
      expect(formatUsd(0.004), '<\$0.01');
      expect(formatUsd(1.256), '\$1.26');
    });
  });

  Map<String, Object?> row(String scope, String unit, num used, num? limit, {String level = 'ok', bool approved = false}) => {
        'scope': scope, 'key': scope, 'unit': unit, 'used': used, 'limit': limit,
        'ratio': limit == null ? null : used / limit, 'level': level, 'approved': approved,
      };

  group('budget mapping (real budget.get shape)', () {
    test('reads usd rows from status; tokens rows are kept but not the card figure', () {
      final b = UsageBudget.fromJson({
        'budget': {'daily': {'usd': 5.0}, 'tzOffsetMinutes': 0},
        'status': [row('daily', 'tokens', 100, 1000), row('daily', 'usd', 1.5, 5)],
      })!;
      expect(b.rows.length, 2);
      expect(b.limitUsd, 5.0);
      expect(b.spentUsd, 1.5);
      expect(b.hasLimit, isTrue);
      expect(b.blocking, isFalse);
    });
    test('exceeded and unapproved blocks; approved stops blocking', () {
      final over = UsageBudget.fromJson({
        'budget': {},
        'status': [row('daily', 'usd', 5.5, 5, level: 'exceeded')],
      })!;
      expect(over.blocking, isTrue);
      final e = BudgetExceeded.from(over);
      expect(e.limitUsd, 5.0);
      expect(e.spentUsd, 5.5);
      final ok = UsageBudget.fromJson({
        'budget': {},
        'status': [row('daily', 'usd', 5.5, 5, level: 'exceeded', approved: true)],
      })!;
      expect(ok.blocking, isFalse);
      expect(ok.overrunApproved, isTrue);
    });
    test('headline is the daily usd row only: a lone session row is never promoted', () {
      final onlySession = UsageBudget.fromJson({
        'budget': {},
        'status': [row('session', 'usd', 6, 5, level: 'exceeded')],
      })!;
      expect(onlySession.primary, isNull);
      expect(onlySession.limitUsd, isNull);
      expect(onlySession.hasLimit, isFalse);
      expect(onlySession.blocking, isTrue); // it still blocks and can be approved
      expect(onlySession.approveLiftsDaily, isFalse); // keyed off fresh daily rows
    });
    test('daily row headlines over a session row', () {
      final b = UsageBudget.fromJson({
        'budget': {},
        'status': [row('session', 'usd', 1, 2), row('daily', 'usd', 3, 9)],
      })!;
      expect(b.limitUsd, 9.0);
    });
    test('no status rows: ready but no limit; non-budget reply is null (unavailable)', () {
      expect(UsageBudget.fromJson({'budget': {}, 'status': []})!.hasLimit, isFalse);
      expect(UsageBudget.fromJson({'ok': true}), isNull);
      expect(UsageBudget.fromJson('nope'), isNull);
    });
    test('only ok|warn|exceeded are accepted; anything else fails the parse, never "ok"', () {
      for (final bad in ['OK', 'critical', '', null]) {
        expect(
          () => UsageBudget.fromJson({'budget': {}, 'status': [{...row('daily', 'usd', 1, 5), 'level': bad}]}),
          throwsFormatException,
        );
      }
      for (final good in ['ok', 'warn', 'exceeded']) {
        expect(UsageBudget.fromJson({'budget': {}, 'status': [row('daily', 'usd', 1, 5, level: good)]})!.rows.single.level, good);
      }
      // warn is not blocking
      expect(UsageBudget.fromJson({'budget': {}, 'status': [row('daily', 'usd', 4.5, 5, level: 'warn')]})!.blocking, isFalse);
      // ratio >= 1 with level ok does not block: level is the only signal
      expect(UsageBudget.fromJson({'budget': {}, 'status': [row('daily', 'usd', 6, 5, level: 'ok')]})!.blocking, isFalse);
    });
    test('approve never sends an empty or blank sessionId', () {
      expect(() => budgetApproveArgs(''), throwsArgumentError);
      expect(() => budgetApproveArgs('  '), throwsArgumentError);
      expect(BudgetApproveResult.countFrom({'approved': 2}), 2);
      expect(BudgetApproveResult.countFrom({}), isNull);
      expect(BudgetApproveResult.needsReread(0), isFalse);
      expect(BudgetApproveResult.needsReread(1), isTrue);
      expect(BudgetApproveResult.needsReread(null), isTrue);
    });
    test('approveLiftsDaily: any exceeded unapproved daily row, any unit', () {
      UsageBudget mk(List<Map<String, Object?>> r) => UsageBudget.fromJson({'budget': {}, 'status': r})!;
      expect(mk([row('daily', 'usd', 6, 5, level: 'exceeded')]).approveLiftsDaily, isTrue);
      expect(mk([row('daily', 'tokens', 9, 5, level: 'exceeded'), row('session', 'usd', 6, 5, level: 'exceeded')]).approveLiftsDaily, isTrue);
      expect(mk([row('session', 'usd', 6, 5, level: 'exceeded')]).approveLiftsDaily, isFalse);
      expect(mk([row('daily', 'usd', 6, 5, level: 'exceeded', approved: true)]).approveLiftsDaily, isFalse);
    });
    test('arg builders', () {
      expect(budgetSetPatch(5), [{'daily': {'usd': 5}}]);
      expect(budgetSetPatch(null), [{'daily': {'usd': null}}]);
      expect(budgetApproveArgs('s1'), [{'sessionId': 's1'}]);
      expect(budgetGetArgs(), [<String, Object?>{}]);
      expect(budgetGetArgs('s1'), [{'sessionId': 's1'}]);
    });
  });

  group('budget_exceeded is typed', () {
    test('recognized by substring in strings and maps; never reads amounts from the error', () {
      expect(BudgetExceeded.tryParse('budget_exceeded: budget_exceeded'), isNotNull);
      expect(BudgetExceeded.tryParse('reev.error.BUDGET_EXCEEDED'), isNotNull);
      expect(BudgetExceeded.tryParse('daily usd budget reached (5.1 of 5); approve to continue'), isNotNull);
      expect(BudgetExceeded.tryParse('budget_exceeded')!.limitUsd, isNull);
    });
    test('other errors are not mistaken for it', () {
      expect(BudgetExceeded.tryParse('usage store unavailable'), isNull);
    });
  });

  group('Usage section: cost card', () {
    testWidgets('exact cost shows plain; estimated or unpriced shows ~ and the unpriced note', (t) async {
      final c = SettingsController.fixture()
        ..usage = const UsageSnapshot(
          totalTokens: 1, peakTokens: 1, currentStreak: 1, longestStreak: 1, cacheHitRate: 0.5,
          daily: [1], costUsd: 1.5,
        );
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(t.widget<Text>(find.byKey(const ValueKey('usage-cost'))).data, '\$1.50');
      c.update((s) => s.usage = const UsageSnapshot(
        totalTokens: 1, peakTokens: 1, currentStreak: 1, longestStreak: 1, cacheHitRate: 0.5,
        daily: [1], costUsd: 1.5, costEstimated: true, unpricedCalls: 3,
      ));
      await t.pumpAndSettle();
      expect(t.widget<Text>(find.byKey(const ValueKey('usage-cost'))).data, '~\$1.50');
      expect(find.text(L(t).settingsBudgetCostUnpriced(3)), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('no cost field: a dash, never \$0.00', (t) async {
      final c = SettingsController.fixture();
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(t.widget<Text>(find.byKey(const ValueKey('usage-cost'))).data, '-');
    });
  });

  group('BudgetSection (inside Usage)', () {
    UsageBudget _b(double limit, double used, {String level = 'ok', bool approved = false}) =>
        UsageBudget(rows: [
          BudgetRow(scope: 'daily', unit: 'usd', used: used, limit: limit, ratio: used / limit, level: level, approved: approved),
        ]);
    SettingsController ctl(UsageBudget? b, {List<double?>? sets, List<String>? log, bool? dailyLifted = false}) {
      final c = SettingsController.fixture()..budget = b;
      c.onBudgetSet = (v) async {
        sets?.add(v);
        return null;
      };
      c.onBudgetApprove = () async {
        log?.add('approve');
        return BudgetApproveResult(dailyLifted: dailyLifted);
      };
      return c;
    }

    testWidgets('shows limit and spend; blocking state offers approve and calls the hook', (t) async {
      final log = <String>[];
      final c = ctl(_b(5, 5.2, level: 'exceeded'), log: log);
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(t.widget<Text>(find.byKey(const ValueKey('budget-limit-text'))).data, '\$5.00');
      expect(find.text('${L(t).settingsBudgetSpent}: \$5.20'), findsOneWidget);
      expect(find.byKey(const ValueKey('budget-status')), findsOneWidget);
      await t.ensureVisible(find.byKey(const ValueKey('budget-approve')));
      await t.tap(find.byKey(const ValueKey('budget-approve')));
      await t.pumpAndSettle();
      expect(log, ['approve']);
      expect(find.text(L(t).settingsBudgetApproved), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('daily row exceeded: warning shown before the tap; fresh daily row adds the after sentence', (t) async {
      final log = <String>[];
      final c = ctl(_b(5, 5.2, level: 'exceeded'), log: log, dailyLifted: true);
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(find.byKey(const ValueKey('budget-approve-warning')), findsOneWidget);
      await t.ensureVisible(find.byKey(const ValueKey('budget-approve')));
      await t.tap(find.byKey(const ValueKey('budget-approve')));
      await t.pumpAndSettle();
      expect(find.text(L(t).settingsBudgetDailyLifted), findsOneWidget);
    });

    testWidgets('daily not lifted: plain approved text, no daily sentence', (t) async {
      final c = ctl(_b(5, 5.2, level: 'exceeded'), dailyLifted: false);
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      await t.ensureVisible(find.byKey(const ValueKey('budget-approve')));
      await t.tap(find.byKey(const ValueKey('budget-approve')));
      await t.pumpAndSettle();
      expect(find.text(L(t).settingsBudgetApproved), findsOneWidget);
    });

    testWidgets('session row blocking, daily fine: headline says no limit, Approve shows, daily warning does not', (t) async {
      final c = SettingsController.fixture()
        ..budget = UsageBudget(rows: [
          const BudgetRow(scope: 'session', unit: 'usd', used: 6, limit: 5, ratio: 1.2, level: 'exceeded'),
          const BudgetRow(scope: 'daily', unit: 'usd', used: 1, limit: 20, ratio: 0.05, level: 'ok'),
        ])
        ..onBudgetApprove = (() async => const BudgetApproveResult(dailyLifted: false));
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(t.widget<Text>(find.byKey(const ValueKey('budget-limit-text'))).data, '\$20.00'); // daily headline
      expect(find.byKey(const ValueKey('budget-approve')), findsOneWidget);
      expect(find.byKey(const ValueKey('budget-approve-warning')), findsNothing);
    });

    testWidgets('only a session limit exists: card shows no daily limit', (t) async {
      final c = SettingsController.fixture()
        ..budget = const UsageBudget(rows: [
          BudgetRow(scope: 'session', unit: 'usd', used: 1, limit: 5, ratio: 0.2, level: 'ok'),
        ]);
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(find.text(L(t).settingsBudgetNoLimit), findsOneWidget);
    });

    testWidgets('approved overrun hides the approve button', (t) async {
      final c = ctl(_b(5, 6, level: 'exceeded', approved: true));
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(find.byKey(const ValueKey('budget-approve')), findsNothing);
      expect(find.byKey(const ValueKey('budget-status')), findsOneWidget);
    });

    testWidgets('save validates, then sends the number; remove sends null', (t) async {
      final sets = <double?>[];
      final c = ctl(_b(5, 1), sets: sets);
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      final field = find.byType(EditableText).last;
      await t.ensureVisible(field);
      await t.enterText(field, '-3');
      await t.tap(find.byKey(const ValueKey('budget-save')));
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('budget-invalid')), findsOneWidget);
      expect(sets, isEmpty);
      await t.enterText(field, '12.5');
      await t.tap(find.byKey(const ValueKey('budget-save')));
      await t.pumpAndSettle();
      expect(sets, [12.5]);
      expect(find.text(L(t).settingsBudgetSaved), findsOneWidget);
      await t.tap(find.byKey(const ValueKey('budget-remove')));
      await t.pumpAndSettle();
      expect(sets, [12.5, null]);
    });

    testWidgets('hook error text is shown, not swallowed', (t) async {
      final c = ctl(_b(5, 1));
      c.onBudgetSet = (_) async => 'hub refused';
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      await t.enterText(find.byType(EditableText).last, '9');
      await t.ensureVisible(find.byKey(const ValueKey('budget-save')));
      await t.tap(find.byKey(const ValueKey('budget-save')));
      await t.pumpAndSettle();
      expect(find.text('hub refused'), findsOneWidget);
    });

    testWidgets('null budget with the channel loaded says unavailable, no fake "no limit"', (t) async {
      final c = SettingsController.fixture()..budget = null;
      c.onBudgetSet = (_) async => null;
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c), lg);
      expect(find.text(L(t).settingsBudgetUnavailable), findsOneWidget);
      expect(find.text(L(t).settingsBudgetNoLimit), findsNothing);
    });

    testWidgets('Arabic, 390 wide, no overflow', (t) async {
      final c = ctl(_b(5, 5.2, level: 'exceeded'));
      await pumpAt(t, settingsApp(section: SettingsSectionId.usage, controller: c, rtl: true), const Size(390, 844));
      expect(find.text(L(t).settingsBudgetTitle), findsOneWidget);
      expect(realException(t), isNull);
    });
  });
}
