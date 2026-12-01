import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Color _flat(Color fg, Color bg) => Color.alphaBlend(fg, bg);

Widget _sample(ReevThemeSpec spec, bool ar) {
  final theme = ReevThemes.build(spec);
  return Theme(
    data: theme,
    child: Directionality(
      textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
      child: Builder(
        builder: (context) {
          final c = context.colors;
          return Container(
            color: c.background,
            padding: const EdgeInsets.all(10),
            child: DefaultTextStyle(
              style: context.typography.base.copyWith(color: c.foreground),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    spec.name(ar),
                    style: context.typography.lg.copyWith(color: c.foreground),
                  ),
                  const SizedBox(height: 6),
                  Align(
                    alignment: AlignmentDirectional.centerEnd,
                    child: Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 10,
                        vertical: 6,
                      ),
                      decoration: BoxDecoration(
                        color: c.secondary,
                        borderRadius: BorderRadius.circular(14),
                        border: Border.all(color: c.border),
                      ),
                      child: Text(
                        ar ? 'اصلح الخطأ في الاختبار' : 'Fix the failing test',
                      ),
                    ),
                  ),
                  const SizedBox(height: 6),
                  Text(
                    ar
                        ? 'تم تعديل الملف وتشغيل الاختبارات بنجاح.'
                        : 'Updated the file and all tests pass.',
                  ),
                  const SizedBox(height: 4),
                  ReevPillRow(
                    title: ar ? 'تشغيل الأوامر' : 'Run commands',
                    subtitle: ar ? 'يتطلب موافقة' : 'Needs approval',
                    leading: const Icon(Icons.terminal),
                    trailing: const Icon(Icons.chevron_right),
                    selected: true,
                  ),
                  Row(
                    children: [
                      ReevButton(
                        label: ar ? 'إرسال' : 'Send',
                        onPressed: () {},
                      ),
                      const SizedBox(width: 6),
                      ReevBadge(
                        status: ReevBadgeStatus.success,
                        label: ar ? 'تم' : 'Done',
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
  test('library has >= 10 dark and >= 10 light themes, unique ids', () {
    expect(ReevThemes.dark.length, greaterThanOrEqualTo(10));
    expect(ReevThemes.light.length, greaterThanOrEqualTo(10));
    final ids = ReevThemes.all.map((s) => s.id).toSet();
    expect(ids.length, ReevThemes.all.length);
    expect(ReevThemes.dark.any((s) => s.id == 'oled'), isTrue);
    expect(ReevThemes.light.any((s) => s.id == 'pure-white'), isTrue);
    expect(ReevThemes.byId('nope').id, 'zai-dark');
    for (final s in ReevThemes.all) {
      expect(s.nameEn, isNotEmpty);
      expect(s.nameAr, matches(RegExp(r'[\u0600-\u06FF]')));
      expect(s.nameAr, isNot(matches(RegExp(r'[\u4e00-\u9fff]'))));
    }
  });

  test('original 6 dark variants come first with original names', () {
    expect(ReevThemes.dark.take(6).map((s) => s.id), [
      'zai-dark',
      'oled',
      'midnight',
      'graphite',
      'navy',
      'dim',
    ]);
    expect(ReevThemes.dark.first.nameEn, 'Default Dark');
    expect(ReevThemes.byId('oled-black').id, 'oled');
    expect(ReevThemes.byId('navy').nameEn, 'Deep Navy');
    expect(ReevThemes.byId('navy').colors.background, const Color(0xFF090D18));
    expect(ReevThemes.byId('navy').colors.header, const Color(0xFF0E1424));
    expect(ReevThemes.byId('navy').colors.card, const Color(0xFF10182A));
    expect(ReevThemes.byId('dim').colors.accent, const Color(0xFF001D3D));
    expect(ReevThemes.byId('dim').colors.brand, const Color(0xFFFFFFFF));
    expect(ReevThemes.byId('dim').colors.card, const Color(0xFF292B2F));
    expect(ReevThemes.byId('navy').colors.popover, const Color(0xFF182238));
  });

  test('exact web palettes are verbatim; OLED and white are pure', () {
    expect(ReevThemes.byId('zai-dark').colors, same(ReevColors.zaiDark));
    expect(ReevThemes.byId('zai-light').colors, same(ReevColors.zaiLight));
    expect(ReevThemes.byId('oled').colors.background, const Color(0xFF000000));
    expect(
      ReevThemes.byId('pure-white').colors.background,
      const Color(0xFFFFFFFF),
    );
  });

  group('contrast (derived themes)', () {
    for (final s in ReevThemes.all.where((s) => !s.exact)) {
      test(s.id, () {
        final c = s.colors;
        final bg = c.background;
        expect(
          ReevThemeSpec.contrastRatio(c.foreground, bg),
          greaterThan(7),
          reason: 'text on background',
        );
        expect(
          ReevThemeSpec.contrastRatio(c.foreground, c.card),
          greaterThan(7),
          reason: 'text on card',
        );
        expect(
          ReevThemeSpec.contrastRatio(c.primaryForeground, c.primary),
          greaterThanOrEqualTo(4.5),
          reason: 'button label',
        );
        expect(
          ReevThemeSpec.contrastRatio(c.brand, bg),
          greaterThanOrEqualTo(3),
          reason: 'accent vs background (ring / icon, 3:1)',
        );
        expect(
          ReevThemeSpec.contrastRatio(
            _flat(c.foregroundSubtle, c.card),
            c.card,
          ),
          greaterThanOrEqualTo(3.5),
          reason: 'secondary text on card',
        );
        // Glass: underlay alpha is applied; highContrast is fully opaque.
        expect(s.glass.headerFill(false).a, greaterThanOrEqualTo(0.985));
        expect(s.glass.surfaceFill(true).a, 1.0);
      });
    }
  });

  testWidgets('contact sheet golden (EN LTR and AR RTL)', (t) async {
    t.view.physicalSize = const Size(1500, 1980);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    for (final ar in [false, true]) {
      await t.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          home: Directionality(
            textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
            child: ColoredBox(
              color: const Color(0xFF808080),
              child: GridView.count(
                crossAxisCount: 6,
                childAspectRatio: 1.0,
                padding: const EdgeInsets.all(6),
                mainAxisSpacing: 6,
                crossAxisSpacing: 6,
                children: [
                  for (final s in ReevThemes.all)
                    ClipRRect(
                      borderRadius: BorderRadius.circular(12),
                      child: _sample(s, ar),
                    ),
                ],
              ),
            ),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 300));
      await expectLater(
        find.byType(GridView),
        matchesGoldenFile('goldens/theme_contact_${ar ? 'ar' : 'en'}.png'),
      );
    }
  });
}
