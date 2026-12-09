// A subscription that fails terminally replaces the conversation with the
// error and a way back (reference SessionSubscriptionErrorPanel).
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _app(Widget child, {bool rtl = false, double scale = 1.0}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      builder: (context, child) => MediaQuery(
        data: MediaQuery.of(context).copyWith(textScaler: TextScaler.linear(scale)),
        child: child!,
      ),
      home: Scaffold(body: child),
    );

const _error = 'fault.websocket.connectionClosed: transport closed by host';

void main() {
  testWidgets('a failed subscription replaces the conversation', (t) async {
    t.view.physicalSize = const Size(780, 1688);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final c = FixtureController(const SessionPaneState(
      title: 'Fix login bug',
      subscriptionError: _error,
      rows: [UserInputRow('u1', text: 'the message that was here')],
    ));
    await t.pumpWidget(_app(SessionPane(rowBuilder: shippedRowBuilder(), controller: c)));
    await t.pump(const Duration(milliseconds: 300));

    expect(find.byKey(const Key('subscription-error-panel')), findsOneWidget);
    // The error is shown verbatim: it is the only thing that says what failed.
    expect(find.text(_error), findsOneWidget);
    // The stale list is not behind it.
    expect(find.text('the message that was here'), findsNothing);
    // The composer stays, so the user is not trapped.
    expect(find.byKey(const Key('composer-field')), findsOneWidget);

    await t.tap(find.byKey(const Key('subscription-error-reconnect')));
    await t.pump();
    expect(c.reconnects, 1);
  });

  testWidgets('a healthy subscription shows no panel', (t) async {
    t.view.physicalSize = const Size(780, 1688);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final c = FixtureController(const SessionPaneState(
      title: 'Fix login bug',
      rows: [UserInputRow('u1', text: 'hello')],
    ));
    await t.pumpWidget(_app(SessionPane(rowBuilder: shippedRowBuilder(), controller: c)));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('subscription-error-panel')), findsNothing);
    expect(find.text('hello'), findsOneWidget);
  });

  testWidgets('Arabic 2x: the long error wraps, nothing overflows', (t) async {
    t.view.physicalSize = const Size(780, 1688);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final c = FixtureController(const SessionPaneState(
      title: 'إصلاح خطأ الدخول',
      subscriptionError:
          'fault.websocket.connectionClosed: closed by the remote host while reconnecting to the workspace gateway',
    ));
    await t.pumpWidget(_app(SessionPane(rowBuilder: shippedRowBuilder(), controller: c), rtl: true, scale: 2.0));
    await t.pump(const Duration(milliseconds: 300));
    expect(t.takeException(), isNull);
    expect(find.byKey(const Key('subscription-error-panel')), findsOneWidget);
  });
}
