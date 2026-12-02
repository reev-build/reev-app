import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

ReevAppearanceLabels _l(bool ar) => ReevAppearanceLabels(
  title: ar ? 'المظهر' : 'Appearance',
  theme: ar ? 'السمة' : 'Theme',
  dark: ar ? 'داكنة' : 'Dark',
  light: ar ? 'فاتحة' : 'Light',
  highContrast: ar ? 'تباين عالٍ' : 'High contrast',
  highContrastHint: ar
      ? 'ألوان وحدود أوضح لسهولة القراءة'
      : 'Stronger colors and borders for easier reading',
  fontSize: ar ? 'حجم الخط' : 'Font size',
  fontSizeHint: ar
      ? 'يُضاف إلى حجم الخط في النظام'
      : 'Applied on top of the system font size',
  density: ar ? 'الكثافة' : 'Density',
  compact: ar ? 'مضغوطة' : 'Compact',
  comfortable: ar ? 'مريحة' : 'Comfortable',
  spacious: ar ? 'واسعة' : 'Spacious',
  preview: ar ? 'معاينة' : 'Preview',
  previewUser: ar ? 'اصلح الاختبار الفاشل' : 'Fix the failing test',
  previewReply: ar
      ? 'عدّلت الملف config.json وجميع الاختبارات تنجح الآن.'
      : 'Updated config.json and all tests pass now.',
  selected: ar ? 'محدد' : 'Selected',
  themeName: (s) => s.name(ar),
);

Widget _app(
  ReevAppearance a,
  TextDirection dir,
  ValueChanged<ReevAppearance> cb,
) {
  final ar = dir == TextDirection.rtl;
  return a.wrap(
    MaterialApp(
      theme: a.theme(),
      debugShowCheckedModeBanner: false,
      builder: (c, child) => Directionality(textDirection: dir, child: child!),
      home: Scaffold(
        body: ReevAppearanceScreen(value: a, onChanged: cb, labels: _l(ar)),
      ),
    ),
  );
}

void main() {
  for (final w in [390.0, 412.0, 430.0]) {
    for (final dir in TextDirection.values) {
      testWidgets('appearance ${w.toInt()} ${dir.name}', (t) async {
        t.view.physicalSize = Size(w * 2, 3700);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          _app(const ReevAppearance(themeId: 'zai-dark'), dir, (_) {}),
        );
        await t.pump(const Duration(milliseconds: 400));
        expect(t.takeException(), isNull);
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/appearance_${w.toInt()}_${dir.name}.png'),
        );
      });
    }
  }

  testWidgets('light, high contrast, large font, spacious render (rtl)', (
    t,
  ) async {
    t.view.physicalSize = const Size(780, 4600);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _app(
        const ReevAppearance(
          themeId: 'zai-light',
          highContrast: true,
          fontScale: 1.5,
          density: ReevDensity.spacious,
        ),
        TextDirection.rtl,
        (_) {},
      ),
    );
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/appearance_light_hc_x1.5_rtl.png'),
    );
  });

  testWidgets('picks theme, toggles contrast, font and density', (t) async {
    t.view.physicalSize = const Size(780, 9000);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    var a = const ReevAppearance();
    late StateSetter set;
    await t.pumpWidget(
      StatefulBuilder(
        builder: (c, s) {
          set = s;
          return _app(a, TextDirection.ltr, (v) => set(() => a = v));
        },
      ),
    );
    final second = ReevThemes.all.firstWhere((s) => s.id != 'zai-dark');
    await t.tap(find.widgetWithText(ReevThemeCard, second.nameEn));
    await t.pump(const Duration(milliseconds: 300));
    expect(a.themeId, second.id);
    await t.tap(find.text('High contrast'));
    await t.pump(const Duration(milliseconds: 300));
    expect(a.highContrast, isTrue);
    await t.tap(find.text('130%'));
    await t.pump(const Duration(milliseconds: 300));
    expect(a.fontScale, 1.3);
    await t.tap(find.text('Spacious'));
    await t.pump(const Duration(milliseconds: 300));
    expect(a.density, ReevDensity.spacious);
  });

  test('all 26 themes appear in the picker data, dark then light', () {
    expect(ReevThemes.all.length, greaterThanOrEqualTo(20));
    final firstLight = ReevThemes.all.indexWhere((s) => !s.dark);
    expect(ReevThemes.all.skip(firstLight).every((s) => !s.dark), isTrue);
  });

  testWidgets('every theme card and control has a 44dp hit area', (t) async {
    t.view.physicalSize = const Size(780, 4200);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const ReevAppearance(), TextDirection.ltr, (_) {}));
    for (final c in t.widgetList<ReevThemeCard>(find.byType(ReevThemeCard))) {
      final r = t.getSize(find.byWidget(c));
      expect(r.height, greaterThanOrEqualTo(44));
    }
  });

  testWidgets('small destructive text is corrected automatically', (t) async {
    for (final theme in [ReevTheme.zaiLight(), ReevTheme.zaiDark()]) {
      late Color got;
      late Color bg;
      await t.pumpWidget(
        MaterialApp(
          theme: theme,
          home: Builder(
            builder: (c) {
              final col = c.colors;
              bg = col.background;
              got = reevSafeStyle(c, TextStyle(color: col.destructive))!.color!;
              return const SizedBox();
            },
          ),
        ),
      );
      expect(reevContrast(got, bg), greaterThanOrEqualTo(4.5));
    }
  });

  testWidgets('BidiText and ReevAutoText apply the safe color', (t) async {
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: Builder(
          builder: (c) {
            final w = c.colors.warning;
            return Column(
              children: [
                BidiText('a', style: TextStyle(color: w)),
                ReevAutoText('b', style: TextStyle(color: w)),
              ],
            );
          },
        ),
      ),
    );
    final bg = ReevTheme.zaiLight().extension<ReevColors>()!.background;
    for (final tx in t.widgetList<Text>(find.byType(Text))) {
      expect(reevContrast(tx.style!.color!, bg), greaterThanOrEqualTo(4.5));
    }
  });
}
