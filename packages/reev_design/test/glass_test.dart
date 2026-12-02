import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

Widget wrap(Widget child, {ThemeData? theme, bool highContrast = false}) {
  return MaterialApp(
    theme: theme ?? ReevTheme.zaiLight(),
    home: MediaQuery(
      data: MediaQueryData(
        highContrast: highContrast,
        viewPadding: const EdgeInsets.only(top: 24),
      ),
      child: Scaffold(body: Stack(children: [child])),
    ),
  );
}

void main() {
  group('ReevGlassHeader', () {
    testWidgets('is a single blurred layer, sigma capped at 12', (
      tester,
    ) async {
      await tester.pumpWidget(
        wrap(
          const ReevGlassHeader(
            title: Text('Session'),
            blurSigma: 40, // over the cap
          ),
        ),
      );
      final filters = find.byType(BackdropFilter);
      expect(
        filters,
        findsOneWidget,
        reason: 'exactly one blur layer in the header',
      );
      final blur =
          tester.widget<BackdropFilter>(filters.first).filter as ImageFilter;
      // ImageFilter.blur stores sigma; capped at maxBlurSigma (12)
      expect(blur, isA<ImageFilter>());
      final glass = ReevGlass.zaiLight;
      expect(glass.clampSigma(40), glass.maxBlurSigma);
    });

    testWidgets('drops to opaque tint under highContrast (no BackdropFilter)', (
      tester,
    ) async {
      await tester.pumpWidget(
        wrap(const ReevGlassHeader(title: Text('Session')), highContrast: true),
      );
      expect(find.byType(BackdropFilter), findsNothing);
      final container = tester.widget<Container>(
        find
            .ancestor(
              of: find.text('Session'),
              matching: find.byType(Container),
            )
            .first,
      );
      expect(
        (container.decoration! as BoxDecoration).color,
        ReevGlass.zaiLight.headerTintOpaque,
      );
    });

    testWidgets(
      'floats below the safe area with header gap and min height 52',
      (tester) async {
        await tester.pumpWidget(wrap(const ReevGlassHeader(title: Text('T'))));
        final pos = tester.getTopLeft(find.byType(ReevGlassHeader).first);
        final g = ReevGlass.zaiLight;
        expect(pos.dy, 24 + g.headerTop); // safe area 24 + top offset
        expect(pos.dx, g.headerGap);
        expect(
          tester.getSize(find.byType(ReevGlassHeader).first).height,
          greaterThanOrEqualTo(52),
        );
      },
    );

    testWidgets('headerSpace reserves top + height + margin', (tester) async {
      expect(ReevGlass.zaiLight.headerSpace, 4 + 52 + 12);
    });

    testWidgets('header buttons are flat 48dp targets', (tester) async {
      await tester.pumpWidget(
        wrap(
          const ReevGlassHeader(
            title: Text('S'),
            trailing: [
              ReevGlassHeaderButton(icon: Icons.settings, tooltip: 'Settings'),
            ],
          ),
        ),
      );
      expect(tester.getSize(find.byType(ReevGlassHeaderButton)).height, 48);
      final material = tester.widget<Material>(
        find
            .ancestor(
              of: find.byIcon(Icons.settings),
              matching: find.byType(Material),
            )
            .first,
      );
      expect(
        material.color,
        const Color(0x00000000),
        reason: 'children stay flat inside the glass bar',
      );
    });
  });

  group('ReevFakeGlass', () {
    testWidgets('never uses BackdropFilter (blur budget)', (tester) async {
      await tester.pumpWidget(wrap(const ReevFakeGlass(child: Text('card'))));
      expect(find.byType(BackdropFilter), findsNothing);
      expect(find.text('card'), findsOneWidget);
    });

    testWidgets('has tint, border and top highlight', (tester) async {
      await tester.pumpWidget(wrap(const ReevFakeGlass(child: Text('card'))));
      final container = tester.widget<Container>(
        find
            .ancestor(of: find.text('card'), matching: find.byType(Container))
            .first,
      );
      final deco = container.decoration! as BoxDecoration;
      expect(deco.border!.top.color, ReevGlass.zaiLight.surfaceBorder);
      expect(container.foregroundDecoration, isA<BoxDecoration>());
    });
  });

  group('glass theme wiring', () {
    test('both themes carry ReevGlass', () {
      expect(ReevTheme.zaiLight().extension<ReevGlass>(), ReevGlass.zaiLight);
      expect(ReevTheme.zaiDark().extension<ReevGlass>(), ReevGlass.zaiDark);
    });

    testWidgets('glass button variant uses surface tint', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiDark(),
          home: const Scaffold(
            body: ReevButton(label: 'G', variant: ReevButtonVariant.glass),
          ),
        ),
      );
      final container = tester.widget<Container>(
        find
            .ancestor(of: find.text('G'), matching: find.byType(Container))
            .first,
      );
      final deco = container.decoration! as BoxDecoration;
      expect(deco.color, ReevGlass.zaiDark.surfaceFill(false));
      expect(deco.border!.top.color, ReevGlass.zaiDark.surfaceBorder);
    });
  });
}
