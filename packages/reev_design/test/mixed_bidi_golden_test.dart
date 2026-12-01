import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

const _lines = [
  'ملف src/app.ts تم تعديله',
  'الفرع feature/login-fix',
  'نموذج gpt-4o',
  'الإصدار (v2.1) بنسبة 100%',
  'Open ملف config.json الآن',
  'السعر \$20 شهريا',
];

Widget _screen(TextDirection dir) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    body: ListView(
      padding: const EdgeInsets.all(12),
      children: [
        ReevPillList(
          label: dir == TextDirection.rtl ? 'مختلط' : 'Mixed',
          children: [
            for (final l in _lines)
              ReevPillRow(
                title: l,
                subtitle: l,
                badge: const ReevBadge(
                  status: ReevBadgeStatus.idle,
                  label: 'gpt-4o',
                ),
              ),
          ],
        ),
        const SizedBox(height: 12),
        for (final l in _lines)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: BidiText(l),
          ),
      ],
    ),
  ),
);

void main() {
  bidiStructureTests();
  for (final dir in TextDirection.values) {
    testWidgets('mixed bidi strings ${dir.name}', (t) async {
      t.view.physicalSize = const Size(780, 1400);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_screen(dir));
      await t.pump(const Duration(milliseconds: 300));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/mixed_bidi_${dir.name}.png'),
      );
    });
  }

  test('isolateLtrTokens keeps Latin runs atomic in mixed strings', () {
    final s = isolateLtrTokens(_lines[0]);
    expect(s.contains('\u2066src/app.ts\u2069'), isTrue);
    expect(stripBidiControls(s), _lines[0]);
    final v = isolateLtrTokens(_lines[3]);
    expect(v.contains('\u2066v2.1\u2069'), isTrue);
    expect(v.contains('\u2066100%\u2069'), isTrue);
  });
}

void bidiStructureTests() {
  // (string, expected paragraph direction by first strong char)
  final cases = <(String, TextDirection)>[
    (_lines[0], TextDirection.rtl),
    (_lines[1], TextDirection.rtl),
    (_lines[2], TextDirection.rtl),
    (_lines[3], TextDirection.rtl),
    (_lines[4], TextDirection.ltr),
    (_lines[5], TextDirection.rtl),
  ];
  for (final ambient in TextDirection.values) {
    testWidgets('pill row + BidiText structure in ${ambient.name} UI', (
      t,
    ) async {
      await t.pumpWidget(_screen(ambient));
      for (final (s, dir) in cases) {
        // Pill title, pill subtitle, paragraph: 3 BidiText per string.
        final finder = find.byWidgetPredicate(
          (w) => w is BidiText && w.text == s,
        );
        expect(finder, findsNWidgets(3), reason: s);
        for (final e in finder.evaluate()) {
          final d = t.widget<Directionality>(
            find
                .descendant(
                  of: find.byWidget(e.widget),
                  matching: find.byType(Directionality),
                )
                .first,
          );
          expect(d.textDirection, dir, reason: s);
          final txt = t.widget<Text>(
            find.descendant(
              of: find.byWidget(e.widget),
              matching: find.byType(Text),
            ),
          );
          expect(txt.textAlign, TextAlign.start);
          final shown = txt.data ?? '';
          // Isolates exist only in RTL paragraphs; LTR keeps logical text.
          expect(shown.contains('\u2066'), dir == TextDirection.rtl, reason: s);
          expect(stripBidiControls(shown), s);
          expect(txt.semanticsLabel ?? shown, isNot(contains('\u2066')));
        }
      }
    });
  }
}
