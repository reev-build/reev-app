import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/session_screen.dart' show activeSessionIdProvider;
import 'package:reev_app/shell/budget_hub.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/hub_error_text.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart' as rs;

void main() {
  Map<String, Object?> reply(num limit, num used) => {
        'budget': {'daily': {'usd': limit}},
        'status': [
          {'scope': 'daily', 'key': 'd', 'unit': 'usd', 'used': used, 'limit': limit, 'ratio': used / limit, 'level': 'ok', 'approved': false},
        ],
      };

  test('budget.get maps the real reply and sends an array; passes the active session id', () async {
    String? method;
    Object? sent;
    final c = ProviderContainer(overrides: [
      activeSessionIdProvider.overrideWith((_) => 's1'),
      hostRpcArgsProvider.overrideWith((_) => (m, args) async {
            method = m;
            sent = args;
            return reply(5, 1.5);
          }),
    ]);
    addTearDown(c.dispose);
    final b = await c.read(budgetProvider.future);
    expect(method, budgetGetMethod);
    expect(sent, [{'sessionId': 's1'}]);
    expect(b!.limitUsd, 5.0);
    expect(b.spentUsd, 1.5);
  });

  test('a hub without the budget channel yields null, which loads as ready', () async {
    final c = ProviderContainer(overrides: [
      hostRpcArgsProvider.overrideWith((_) => (m, args) async {
            throw const rs.TransportError(rs.TransportErrorKind.other, 'unknown method');
          }),
    ]);
    addTearDown(c.dispose);
    expect(await c.read(budgetProvider.future), isNull);
    expect(budgetLoadState(c.read(budgetProvider)).phase, LoadPhase.ready);
  });

  test('set sends a scope-keyed patch; null removes; approve carries the sessionId', () async {
    final calls = <(String, Object?)>[];
    Future<Object?> rpc(String m, List<Object?> a) async {
      calls.add((m, a));
      return {'budget': {}};
    }

    await setBudget(rpc, 7);
    await setBudget(rpc, null);
    final n = await approveBudgetOverrun(rpc, 's9');
    expect(n.count, isNull); // fake reply had no approved count
    await expectLater(approveBudgetOverrun(rpc, ''), throwsArgumentError);
    expect(calls.length, 4); // approve + re-read; the empty id never reached the rpc
    expect(calls[0].$1, budgetSetMethod);
    expect(calls[0].$2, [{'daily': {'usd': 7.0}}]);
    expect(calls[1].$2, [{'daily': {'usd': null}}]);
    expect(calls[2].$1, budgetApproveMethod);
    expect(calls[2].$2, [{'sessionId': 's9'}]);
  });

  testWidgets('budget_exceeded renders as user-facing text, not the raw error', (t) async {
    late String text;
    late String expected;
    await t.pumpWidget(Localizations(
      locale: const Locale('en'),
      delegates: [ReevL10n.delegate, DefaultWidgetsLocalizations.delegate],
      child: Builder(builder: (context) {
        text = hubErrorText(context, 'budget_exceeded: budget_exceeded');
        expected = ReevL10n.of(context).settingsBudgetExceededMessage;
        return const SizedBox();
      }),
    ));
    await t.pumpAndSettle(); // ReevL10n loads asynchronously
    expect(text, expected); // the catalog sentence, no amounts without a budget row
    expect(text, isNot(contains('budget_exceeded')));
  });

  group('approve re-reads the budget; the count never reaches text', () {
    Map<String, Object?> status(bool dailyApproved) => {
          'budget': {},
          'status': [
            {'scope': 'daily', 'key': 'd', 'unit': 'usd', 'used': 6, 'limit': 5, 'ratio': 1.2, 'level': 'exceeded', 'approved': dailyApproved},
          ],
        };

    test('count > 0: daily sentence comes from a daily row with approved true', () async {
      final methods = <String>[];
      Future<Object?> rpc(String m, List<Object?> a) async {
        methods.add(m);
        return m == budgetApproveMethod ? {'approved': 2} : status(true);
      }

      final r = await approveBudgetOverrun(rpc, 's1');
      expect(methods, [budgetApproveMethod, budgetGetMethod]);
      expect(r.dailyLifted, isTrue);
    });

    test('count 2 but daily NOT approved in the fresh read: not lifted (count is not the fact)', () async {
      Future<Object?> rpc(String m, List<Object?> a) async =>
          m == budgetApproveMethod ? {'approved': 2} : status(false);
      expect((await approveBudgetOverrun(rpc, 's1')).dailyLifted, isFalse);
    });

    test('count 0: nothing was exceeded, no re-read', () async {
      final methods = <String>[];
      Future<Object?> rpc(String m, List<Object?> a) async {
        methods.add(m);
        return {'approved': 0};
      }

      final r = await approveBudgetOverrun(rpc, 's1');
      expect(methods, [budgetApproveMethod]);
      expect(r.dailyLifted, isFalse);
    });

    test('re-read fails after a good approve: unknown (null), not an error', () async {
      Future<Object?> rpc(String m, List<Object?> a) async {
        if (m == budgetApproveMethod) return {'approved': 1};
        throw const rs.TransportError(rs.TransportErrorKind.other, 'x');
      }

      expect((await approveBudgetOverrun(rpc, 's1')).dailyLifted, isNull);
    });
  });
}
