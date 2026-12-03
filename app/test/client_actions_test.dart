import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/review_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/client_actions.dart';
import 'package:reev_app/shell/demo.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);

  Future<ProviderContainer> mount(WidgetTester t,
      {List<Override> extra = const []}) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      ...fakeTransportOverrides(),
      ...extra,
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c, child: ReevApp(router: buildRouter())));
    await t.pump(const Duration(milliseconds: 300));
    return c;
  }

  testWidgets('openReview with sessionId only opens latest-turn review',
      (t) async {
    await mount(t);
    handleClientAction({'type': 'openReview', 'sessionId': 's1'});
    await t.pump(const Duration(milliseconds: 300));
    await t.pump(const Duration(milliseconds: 400)); // pages slide in (280 ms)
    final screen =
        t.widget<ReviewScreen>(find.byType(ReviewScreen));
    expect(screen.turnId, isNull); // delta-40: hub resolves latest
    expect(screen.sessionId, 's1');
    expect(t.takeException(), isNull);
  });

  testWidgets('openReview with turnId opens that turn', (t) async {
    await mount(t);
    handleClientAction(
        {'type': 'openReview', 'sessionId': 's1', 'turnId': 't9'});
    await t.pump(const Duration(milliseconds: 300));
    await t.pump(const Duration(milliseconds: 400)); // pages slide in (280 ms)
    final screen = t.widget<ReviewScreen>(find.byType(ReviewScreen));
    expect(screen.turnId, 't9');
    expect(screen.sessionId, 's1');
    expect(t.takeException(), isNull);
  });

  testWidgets('openModelPicker shows the picker and selection dismisses it',
      (t) async {
    await mount(t, extra: [
      modelCatalogProvider.overrideWithValue(const ModelCatalog(
        [ProviderOption('p1', 'Provider One')],
        [ModelOption('p1', 'm1', 'Model One')],
      )),
    ]);
    handleClientAction({'type': 'openModelPicker', 'sessionId': 's1'});
    await t.pumpAndSettle();
    expect(find.text('Model One'), findsOneWidget);
    await t.tap(find.text('Model One'));
    await t.pumpAndSettle();
    expect(find.text('Model One'), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('unknown action types are ignored (additive contract)',
      (t) async {
    await mount(t);
    handleClientAction({'type': 'someFutureAction', 'sessionId': 's1'});
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byType(ReviewScreen), findsNothing);
    expect(t.takeException(), isNull);
  });

  group('DemoPort interception (delta-39 demo)', () {
    test('/review returns the openReview action', () async {
      final r = await DemoPort()
          .sendText(const SendTextRequest(commandId: 'c', sessionId: demoSessionId, text: '/review secrets'));
      expect(r.outcome, SendOutcome.accepted);
      expect(r.clientAction, {'type': 'openReview', 'sessionId': demoSessionId});
    });
    test('/model returns the openModelPicker action', () async {
      final r = await DemoPort().sendText(
          const SendTextRequest(commandId: 'c', sessionId: demoSessionId, text: '/model'));
      expect(r.clientAction,
          {'type': 'openModelPicker', 'sessionId': demoSessionId});
    });
    test('ordinary text carries no action', () async {
      final r = await DemoPort().sendText(const SendTextRequest(
          commandId: 'c', sessionId: demoSessionId, text: 'hello'));
      expect(r.clientAction, isNull);
    });
  });
}
