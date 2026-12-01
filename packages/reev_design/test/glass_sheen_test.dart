import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  testWidgets(
    'FakeGlass highlight fades to its own color at alpha 0 (no grey sheen)',
    (tester) async {
      for (final theme in [ReevTheme.zaiLight(), ReevTheme.zaiDark()]) {
        await tester.pumpWidget(
          MaterialApp(
            theme: theme,
            home: const Scaffold(
              body: ReevFakeGlass(child: SizedBox(width: 50, height: 50)),
            ),
          ),
        );
        final boxes = tester
            .widgetList<Container>(find.byType(Container))
            .toList();
        final g = boxes
            .map((c) => c.foregroundDecoration)
            .whereType<BoxDecoration>()
            .map((d) => d.gradient)
            .whereType<LinearGradient>()
            .first;
        expect(g.colors.last.a, 0);
        expect(g.colors.last.r, g.colors.first.r);
        expect(g.colors.last.g, g.colors.first.g);
        expect(g.colors.last.b, g.colors.first.b);
      }
    },
  );

  testWidgets(
    'header shadow is clipped outside the pill (not under translucent tint)',
    (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: const Scaffold(
            body: Stack(children: [ReevGlassHeader(title: Text('x'))]),
          ),
        ),
      );
      expect(find.byType(ReevOutsideShadow), findsOneWidget);
      expect(find.byType(BackdropFilter), findsOneWidget);
    },
  );

  testWidgets('glass fills are near-opaque: no ghost text behind them', (
    tester,
  ) async {
    for (final theme in [ReevTheme.zaiLight(), ReevTheme.zaiDark()]) {
      final g = theme.extension<ReevGlass>()!;
      expect(g.headerFill(false).a, greaterThanOrEqualTo(0.985));
      expect(g.surfaceFill(false).a, greaterThanOrEqualTo(0.985));
      expect(g.headerFill(true).a, 1.0);
      expect(g.surfaceFill(true).a, 1.0);
      // hue is the token's own tint
      expect(g.headerFill(false).g, g.headerTint.g);
      await tester.pumpWidget(
        MaterialApp(
          theme: theme,
          home: Scaffold(
            body: Stack(
              children: const [
                Text('ghost title behind header'),
                ReevGlassHeader(title: Text('x')),
              ],
            ),
          ),
        ),
      );
      final bar = tester
          .widgetList<Container>(find.byType(Container))
          .map((c) => c.decoration)
          .whereType<BoxDecoration>()
          .firstWhere((d) => d.color != null && d.border != null);
      expect(bar.color!.a, greaterThanOrEqualTo(0.985));
    }
  });
}
