import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

Widget app(String md, TextDirection d) => MaterialApp(
  home: Scaffold(
    body: Directionality(
      textDirection: d,
      child: SingleChildScrollView(child: MarkdownView(text: md)),
    ),
  ),
);

const tbl = '| A | B |\n|---|---|\n| x | y |\n';

void main() {
  group('isRtlText (ported tie rule, table cells)', () {
    test('strictly more RTL letters than A-Za-z', () {
      expect(isRtlText('مرحبا'), isTrue);
      expect(isRtlText('שלום'), isTrue);
      expect(isRtlText('hello'), isFalse);
      expect(isRtlText('مرحبا hello'), isFalse); // 5 vs 5 tie => LTR
      expect(isRtlText('مرحبا بالعالم hi'), isTrue);
      // like the original regex, Arabic-Indic digits (U+0660..) count as RTL
      expect(isRtlText('٣٠'), isTrue);
    });
    test('neutral-only is LTR', () {
      for (final s in ['', '123', '---', '...', '😀', ' ']) {
        expect(isRtlText(s), isFalse, reason: s);
        expect(tableCellDirection(s), TextDirection.ltr);
      }
    });
  });

  group('paragraph direction: first strong', () {
    test('first strong decides, neutrals fall back', () {
      expect(firstStrongDirection('123 مرحبا english'), TextDirection.rtl);
      expect(firstStrongDirection('English مرحبا'), TextDirection.ltr);
      expect(firstStrongDirection('שלום'), TextDirection.rtl);
      expect(firstStrongDirection('...'), TextDirection.ltr);
    });
  });

  group('table column order follows the table first-strong direction', () {
    for (final d in TextDirection.values) {
      testWidgets('latin table in $d', (t) async {
        await t.pumpWidget(app(tbl, d));
        final a = t.getCenter(find.text('A')).dx;
        final b = t.getCenter(find.text('B')).dx;
        // direction is per table (first strong char), not the app's
        expect(a < b, isTrue);
      });
    }
    testWidgets('arabic table in ltr app mirrors to rtl column order', (t) async {
      await t.pumpWidget(
        app('| ا | ب |\n|---|---|\n| ج | د |\n', TextDirection.ltr),
      );
      expect(
        t.getCenter(find.text('ا')).dx > t.getCenter(find.text('ب')).dx,
        isTrue,
      );
    });
    testWidgets('neutral-only cell is ltr; arabic cell rtl', (t) async {
      await t.pumpWidget(
        app('| a | b |\n|---|---|\n| --- | مرحبا |\n', TextDirection.rtl),
      );
      Directionality dirOf(String s) => t.widget<Directionality>(
        find
            .ancestor(of: find.text(s), matching: find.byType(Directionality))
            .first,
      );
      expect(dirOf('---').textDirection, TextDirection.ltr);
      expect(dirOf('مرحبا').textDirection, TextDirection.rtl);
    });
  });
}
