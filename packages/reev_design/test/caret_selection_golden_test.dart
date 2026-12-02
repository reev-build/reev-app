import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Caret and selection goldens for mixed Arabic/Latin strings (RTL checklist:
/// "caret/selection tests with mixed strings").
///
/// Each scenario is ONE focused field so the caret and the selection
/// highlight actually paint. Every case runs under both ambient directions:
/// the string's own paragraph direction (first strong character) must win in
/// both, so the two goldens of a pair differ ONLY in where the field's
/// ambient-dependent chrome sits, never in text order or alignment.
///
/// When reviewing the goldens:
/// - RTL-leading strings right-align, LTR-leading strings left-align, in
///   BOTH ambients.
/// - Edge punctuation never detaches ("...جاهز؟" keeps ؟ at the logical end,
///   "?Which..." would keep ? at the start).
/// - A selection spanning a bidi boundary paints as the correct visual runs:
///   two highlight rectangles for a logically contiguous range that breaks in
///   visual order is CORRECT; a gap or an unhighlighted island is a bug.
/// - The caret sits at the requested logical offset, which at a bidi
///   boundary is NOT necessarily the visual edge of either run.

class _Case {
  const _Case(this.name, this.text, this.caret, this.anchor);
  final String name;
  final String text;

  /// Caret offset for the collapsed-caret golden, and extent offset for the
  /// selection golden.
  final int caret;

  /// Base offset for the selection golden (anchor..caret spans a bidi
  /// boundary or an LTR island).
  final int anchor;
}

const _cases = [
  // RTL sentence with an LTR path island; selection covers the island.
  _Case('rtl_path', 'أصلح ملف src/app.ts الآن', 19, 9),
  // LTR sentence with an RTL word island; selection covers the island.
  _Case('ltr_arabic_island', 'fix the ملف bug', 11, 8),
  // Weak leading run: number-led RTL sentence; selection spans digits+Arabic.
  _Case('number_leading', '100% نجح الاختبار', 5, 0),
  // Alternating scripts; selection crosses the boundary mid-word.
  _Case('alternating', 'مرحبا world مرحبا world', 13, 7),
  // RTL with trailing Arabic question mark; selection covers the flag token.
  _Case('rtl_flag_punct', 'الفرع feature/login-fix جاهز؟', 23, 6),
  // LTR-leading with an RTL tail; selection covers the LTR flag.
  _Case('ltr_flag', 'use --force مع الحذر', 11, 4),
];

Widget _app(TextDirection ambient, Widget child) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, w) => Directionality(textDirection: ambient, child: w!),
  home: Scaffold(
    body: Center(
      child: Padding(padding: const EdgeInsets.all(16), child: child),
    ),
  ),
);

Future<void> _golden(
  WidgetTester t,
  String name,
  TextDirection ambient,
  String text,
  TextSelection selection,
) async {
  t.view.physicalSize = const Size(780, 280);
  t.view.devicePixelRatio = 2;
  addTearDown(t.view.reset);
  final ctl = TextEditingController(text: text);
  addTearDown(ctl.dispose);
  ctl.selection = selection;
  await t.pumpWidget(
    _app(
      ambient,
      ReevTextField(
        controller: ctl,
        autofocus: true,
        cursorOpacityAnimates: false,
        maxLines: 2,
      ),
    ),
  );
  await t.pump(const Duration(milliseconds: 300));
  await expectLater(
    find.byType(MaterialApp),
    matchesGoldenFile('goldens/$name.png'),
  );
}

void main() {
  group('caret/selection goldens, mixed strings', () {
    for (final dir in TextDirection.values) {
      for (final c in _cases) {
        testWidgets(
          'caret ${c.name} ${dir.name}',
          (t) => _golden(
            t,
            'caret_${c.name}_${dir.name}',
            dir,
            c.text,
            TextSelection.collapsed(offset: c.caret),
          ),
        );
        testWidgets(
          'selection ${c.name} ${dir.name}',
          (t) => _golden(
            t,
            'selection_${c.name}_${dir.name}',
            dir,
            c.text,
            TextSelection(baseOffset: c.anchor, extentOffset: c.caret),
          ),
        );
      }
      testWidgets('empty hint alignment ${dir.name}', (t) async {
        t.view.physicalSize = const Size(780, 280);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          _app(
            dir,
            ReevTextField(
              hint: dir == TextDirection.rtl
                  ? 'اكتب رسالة…'
                  : 'Type a message…',
            ),
          ),
        );
        await t.pump(const Duration(milliseconds: 300));
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/caret_hint_${dir.name}.png'),
        );
      });
    }
  });

  group('field direction follows content (RTL rule 7)', () {
    testWidgets('first strong character wins over the ambient direction', (
      t,
    ) async {
      final ctl = TextEditingController();
      addTearDown(ctl.dispose);
      TextDirection dirOf() =>
          t.widget<EditableText>(find.byType(EditableText)).textDirection ??
          Directionality.of(t.element(find.byType(EditableText)));
      await t.pumpWidget(
        _app(TextDirection.rtl, ReevTextField(controller: ctl)),
      );
      // Empty field: ambient (RTL) so the hint stays aligned.
      expect(dirOf(), TextDirection.rtl);
      // English content switches the paragraph to LTR under an RTL ambient.
      ctl.text = 'fix login bug';
      await t.pump();
      expect(dirOf(), TextDirection.ltr);
      // Arabic content switches it back.
      ctl.text = 'أصلح خطأ تسجيل الدخول';
      await t.pump();
      expect(dirOf(), TextDirection.rtl);
      // Clearing returns to ambient.
      ctl.text = '';
      await t.pump();
      expect(dirOf(), TextDirection.rtl);
      // Weak-leading content (digits) then a strong character.
      ctl.text = '100% done';
      await t.pump();
      expect(dirOf(), TextDirection.ltr);
    });

    testWidgets('LTR ambient mirrors the same behavior', (t) async {
      final ctl = TextEditingController();
      addTearDown(ctl.dispose);
      TextDirection dirOf() =>
          t.widget<EditableText>(find.byType(EditableText)).textDirection ??
          Directionality.of(t.element(find.byType(EditableText)));
      await t.pumpWidget(
        _app(TextDirection.ltr, ReevTextField(controller: ctl)),
      );
      expect(dirOf(), TextDirection.ltr);
      ctl.text = 'مرحبا بالعالم';
      await t.pump();
      expect(dirOf(), TextDirection.rtl);
    });
  });
}
