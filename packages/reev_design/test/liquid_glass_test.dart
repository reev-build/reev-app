import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

const _ids = ['zai-dark', 'oled', 'zai-light', 'pure-white'];

Widget _host(ThemeData t, TextDirection d, Widget child, {bool hc = false}) =>
    MaterialApp(
      theme: t,
      debugShowCheckedModeBanner: false,
      builder: (c, w) => MediaQuery(
        data: MediaQuery.of(c).copyWith(highContrast: hc),
        child: Directionality(textDirection: d, child: w!),
      ),
      home: Scaffold(body: Center(child: child)),
    );

Widget _tile(ReevThemeSpec s, bool ar) {
  final theme = ReevThemes.build(s);
  return Theme(
    data: theme,
    child: Directionality(
      textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
      child: Builder(
        builder: (context) {
          final c = context.colors;
          final ty = context.typography;
          Widget line(double w) => Container(
            height: 8,
            width: w,
            margin: const EdgeInsets.symmetric(vertical: 4),
            decoration: BoxDecoration(
              color: c.foreground.withValues(alpha: 0.5),
              borderRadius: BorderRadius.circular(4),
            ),
          );
          return Container(
            color: c.background,
            padding: const EdgeInsets.all(10),
            child: DefaultTextStyle(
              style: ty.base.copyWith(color: c.foreground),
              child: Stack(
                children: [
                  // Page content scrolling under the floating header.
                  Positioned.fill(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        const SizedBox(height: 4),
                        line(180),
                        line(140),
                        line(190),
                        line(120),
                        line(170),
                      ],
                    ),
                  ),
                  Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      ReevLiquidGlass(
                        blur: true,
                        borderRadius: BorderRadius.circular(20),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 12,
                          vertical: 10,
                        ),
                        child: Row(
                          children: [
                            const Icon(Icons.menu, size: 18),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                '${s.name(ar)} · ${ar ? 'جلسة' : 'Session'}',
                                style: ty.lg.copyWith(
                                  color: c.foreground,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                            const Icon(Icons.add, size: 18),
                          ],
                        ),
                      ),
                      const SizedBox(height: 10),
                      ReevLiquidGlass(
                        solid: true,
                        elevated: false,
                        borderRadius: BorderRadius.circular(14),
                        padding: const EdgeInsets.all(10),
                        child: Text(
                          ar
                              ? 'تم تعديل الملف وجميع الاختبارات تعمل.'
                              : 'Updated the file. All tests pass.',
                        ),
                      ),
                      const SizedBox(height: 8),
                      ReevLiquidGlass(
                        borderRadius: BorderRadius.circular(12),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 10,
                          vertical: 8,
                        ),
                        child: Row(
                          children: [
                            const Icon(Icons.terminal, size: 16),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                ar
                                    ? 'الطرفية  flutter test'
                                    : 'Terminal  flutter test',
                                style: ty.caption.copyWith(color: c.foreground),
                              ),
                            ),
                            const Icon(Icons.check, size: 16),
                          ],
                        ),
                      ),
                      const SizedBox(height: 8),
                      ReevLiquidGlass(
                        blur: true,
                        borderRadius: BorderRadius.circular(22),
                        padding: const EdgeInsets.fromLTRB(14, 8, 8, 8),
                        child: Row(
                          children: [
                            Expanded(
                              child: Text(
                                ar ? 'اسأل ريف أي شيء' : 'Ask Reev anything',
                                style: ty.base.copyWith(
                                  color: c.foregroundSubtle,
                                ),
                              ),
                            ),
                            Container(
                              width: 30,
                              height: 30,
                              decoration: BoxDecoration(
                                color: c.primary,
                                shape: BoxShape.circle,
                              ),
                              child: Icon(
                                Icons.arrow_upward,
                                size: 16,
                                color: c.primaryForeground,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          );
        },
      ),
    ),
  );
}

void main() {
  testWidgets('no blur unless opted in; blur sigma capped', (t) async {
    await t.pumpWidget(
      _host(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        const ReevLiquidGlass(child: SizedBox(width: 50, height: 50)),
      ),
    );
    expect(find.byType(BackdropFilter), findsNothing);
    await t.pumpWidget(
      _host(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        const ReevLiquidGlass(
          blur: true,
          child: SizedBox(width: 50, height: 50),
        ),
      ),
    );
    expect(find.byType(BackdropFilter), findsOneWidget);
    await t.pumpWidget(
      _host(
        ReevTheme.zaiDark(),
        TextDirection.ltr,
        const ReevLiquidGlass(
          blur: true,
          child: SizedBox(width: 50, height: 50),
        ),
        hc: true,
      ),
    );
    expect(find.byType(BackdropFilter), findsNothing);
  });

  test('every theme has liquid tokens, neutral (no hue) rim/sheen', () {
    for (final s in ReevThemes.all) {
      final g = s.glass;
      for (final c in [g.rimLight, g.rimDim, g.sheenTop, g.sheenBottom]) {
        expect(
          (c.r - c.g).abs() < 0.01 && (c.g - c.b).abs() < 0.01,
          isTrue,
          reason: '${s.id} rim/sheen must be neutral',
        );
      }
      expect(g.liquidBlurFillAlpha, inInclusiveRange(0.5, 0.8));
      expect(g.maxBlurSigma, lessThanOrEqualTo(12));
    }
    // OLED: black shadow would be invisible, so none is drawn.
    expect(ReevThemes.byId('oled').glass.liquidShadow.first.color.a, 0);
  });

  for (final ar in [false, true]) {
    testWidgets('liquid glass contact sheet ${ar ? 'AR' : 'EN'}', (t) async {
      t.view.physicalSize = const Size(1100, 330);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          home: ColoredBox(
            color: const Color(0xFF808080),
            child: Row(
              children: [
                for (final id in _ids)
                  Expanded(
                    child: Padding(
                      padding: const EdgeInsets.all(4),
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(12),
                        child: _tile(ReevThemes.byId(id), ar),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 300));
      await expectLater(
        find.byType(Row).first,
        matchesGoldenFile('goldens/liquid_${ar ? 'ar' : 'en'}.png'),
      );
    });
  }
}
