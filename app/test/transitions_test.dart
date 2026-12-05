import 'support.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_design/testing.dart';

void main() {
  setUpAll(loadReevTestFonts);

  Future<GoRouter> mount(WidgetTester t, String lang) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(overrides: [
      localeProvider.overrideWith((_) => Locale(lang)),
      ...fakeTransportOverrides(),
    ]);
    addTearDown(c.dispose);
    final router = buildRouter();
    addTearDown(router.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
        container: c, child: ReevApp(router: router)));
    await t.pump(const Duration(milliseconds: 400));
    return router;
  }

  for (final lang in ['en', 'ar']) {
    testWidgets('route push uses a slide transition ($lang)', (t) async {
      final router = await mount(t, lang);
      router.push(Routes.settings);
      await t.pump();
      await t.pump(const Duration(milliseconds: 100));
      expect(find.byType(SlideTransition), findsWidgets);
    });
  }

  // Builder-level check of the offsets (tree scraping of a mid-flight route
  // is timing-sensitive). Reference motion: in from 22% of the width, the
  // outgoing page drifts 30% of that the other way, with a fade.
  for (final (lang, inX, outX) in [
    ('en', 0.22, -0.22 * 0.3),
    ('ar', -0.22, 0.22 * 0.3),
  ]) {
    testWidgets('slide offsets $lang: in from $inX, out to $outX', (t) async {
      const builder = ReevSlidePageTransitionsBuilder();
      final controller = AnimationController(
          vsync: const TestVSync(), duration: const Duration(milliseconds: 300));
      addTearDown(controller.dispose);
      final secondary = AnimationController(
          vsync: const TestVSync(), duration: const Duration(milliseconds: 300));
      addTearDown(secondary.dispose);
      await t.pumpWidget(Directionality(
        textDirection: lang == 'ar' ? TextDirection.rtl : TextDirection.ltr,
        child: Builder(
          builder: (ctx) => builder.buildTransitions(
              _FakeRoute(), ctx, controller, secondary, const SizedBox()),
        ),
      ));
      final slides = t
          .widgetList<SlideTransition>(find.byType(SlideTransition))
          .toList();
      expect(slides, hasLength(2));
      expect(find.byType(FadeTransition), findsWidgets);
      // Outer slide: outgoing parallax. Inner: incoming page. Positions are
      // Tween-driven; compare at the animation endpoints.
      controller.value = 0;
      secondary.value = 1;
      expect(slides.first.position.value, Offset(outX, 0));
      expect(slides.last.position.value, Offset(inX, 0));
      controller.value = 1;
      secondary.value = 0;
      expect(slides.first.position.value, Offset.zero);
      expect(slides.last.position.value, Offset.zero);
    });
  }
}

class _FakeRoute extends PageRoute<void> {
  @override
  Color? get barrierColor => null;
  @override
  String? get barrierLabel => null;
  @override
  bool get maintainState => true;
  @override
  Duration get transitionDuration => const Duration(milliseconds: 300);
  @override
  Widget buildPage(BuildContext context, Animation<double> animation,
          Animation<double> secondaryAnimation) =>
      const SizedBox();
}
