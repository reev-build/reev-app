import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/demo.dart';
import 'package:reev_app/shell/review_hub.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> mount(WidgetTester t, String lang, String location) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => Locale(lang)),
      ...fakeTransportOverrides(),
      reviewProvider.overrideWith(DemoReviewController.new),
    ]);
    addTearDown(c.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c, child: ReevApp(router: buildRouter(initialLocation: location))));
    await t.pump(const Duration(milliseconds: 400));
  }

  for (final lang in ['ar', 'en']) {
    testWidgets('review screen renders the kit on the demo fixture ($lang)',
        (t) async {
      await mount(t, lang, Routes.review(demoTurnId, sessionId: demoSessionId));
      expect(find.byType(ReevReviewPage), findsOneWidget);
      expect(find.text('lib/parser.dart'), findsOneWidget);
      expect(find.text('test/parser_test.dart'), findsOneWidget);
      expect(find.byType(ReevCiPanel), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('latest-turn route (turnId null) renders via delta-40 path',
      (t) async {
    await mount(t, 'en', Routes.reviewSession(demoSessionId));
    expect(find.byType(ReevReviewPage), findsOneWidget);
    expect(find.text('lib/parser.dart'), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
