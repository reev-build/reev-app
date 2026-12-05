import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/session_screen.dart' show activeSessionIdProvider;
import 'package:reev_app/shell/budget_hub.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/hub_error_text.dart';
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
    expect(n, isNull); // fake reply had no approved count
    await expectLater(approveBudgetOverrun(rpc, ''), throwsArgumentError);
    expect(calls.length, 3); // the empty id never reached the rpc
    expect(calls[0].$1, budgetSetMethod);
    expect(calls[0].$2, [{'daily': {'usd': 7.0}}]);
    expect(calls[1].$2, [{'daily': {'usd': null}}]);
    expect(calls[2].$1, budgetApproveMethod);
    expect(calls[2].$2, [{'sessionId': 's9'}]);
  });

  testWidgets('budget_exceeded renders as user-facing text, not the raw error', (t) async {
    late String text;
    await t.pumpWidget(Localizations(
      locale: const Locale('en'),
      delegates: const [DefaultWidgetsLocalizations.delegate],
      child: Builder(builder: (context) {
        text = hubErrorText(context, 'budget_exceeded: budget_exceeded');
        return const SizedBox();
      }),
    ));
    expect(text, contains('Spending budget reached'));
    expect(text, isNot(contains('budget_exceeded')));
  });
}
