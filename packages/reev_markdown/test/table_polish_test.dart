import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' show ReevTheme;
import 'package:reev_markdown/reev_markdown.dart';

const _en = '''| Tool | Status | Duration |
|:---|:---:|---:|
| read_file | Done | 120 ms |
| Bash | Passed `npm test` | 4,200 ms |
| edit | Failed: a very long explanation that must wrap inside the cell instead of running off the screen | 15% |
''';

const _ar = '''| الأداة | الحالة | المدة |
|:---|:---:|---:|
| قراءة ملف | تم | 120 ms |
| الطرفية | نجح `npm test` | 4,200 ms |
| تعديل | فشل: شرح طويل جدا يجب أن يلتف داخل الخلية بدلا من الخروج من الشاشة | 15% |
''';

const _mixed = '''| الاسم | Name | القيمة |
|---|---|---:|
| ملف | src/app/main.ts | 98% |
| Bash | npm test | نجح (120 ms) |
| تعديل src/app.ts | edit | v2.1.3 |
| أحمد | a | 1234567890123456789012345678901234567890 |
''';

const _para7 = '''# PARAGRAPHS

استخدم `npm install` لتثبيت الحزم ثم شغّل `pnpm dev` على المنفذ 3000.

`npm install` أمر يثبّت كل الحزم المطلوبة للمشروع.

راجع https://docs.reev.app/guide/ للمزيد من التفاصيل.

حدّثت الملف src/app/main.ts وأضفت **الفرع** feature/login-fix ثم رفعته.

The file ملف الإعدادات.json was updated: تم التحديث بنجاح (v2.1).

السعر 1,234.50 جنيه، الخصم 15% والإصدار v2.1.3 من gpt-4o.

اكتب Hello World ثم اضغط Enter.

# BULLET LIST

- **الأداة:** استخدم `git rebase -i` قبل الدمج.
- Deploy to **production** بعد مراجعة الكود.
- رابط الدعم https://reev.app/help/ متاح 24 ساعة.
- Check `src/ملف.ts` for errors.

# TABLE

| الحالة | Tool | الأداة |
|---|---|---|
| تم (120 ms) | read_file | قراءة ملف |
| نجح 98% | npm test | Bash |
| Failed: خطأ | edit | تعديل src/app.ts |
''';

Widget _host(String md, {required bool dark, bool rtl = false, double w = 390, List<(String, String)>? saved}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    home: Directionality(
      textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
      child: Scaffold(
        body: SingleChildScrollView(
          padding: const EdgeInsets.all(12),
          child: MarkdownView(
            text: md,
            context: MdContext(
              labels: rtl ? const MdLabels.ar() : const MdLabels(),
              onSaveTable: saved == null ? null : (n, c) async => saved.add((n, c)),
            ),
          ),
        ),
      ),
    ),
  );
}

void main() {
  final docs = {'en': _en, 'ar': _ar, 'mixed': _mixed};

  for (final w in [390.0, 412.0, 430.0]) {
    for (final dark in [false, true]) {
      docs.forEach((name, md) {
        testWidgets('table golden $name ${w.toInt()} ${dark ? 'dark' : 'light'}', (t) async {
          t.view.physicalSize = Size(w * 2, 520 * 2);
          t.view.devicePixelRatio = 2;
          addTearDown(t.view.reset);
          await t.pumpWidget(_host(md, dark: dark, rtl: name == 'ar'));
          await t.pump();
          expect(t.takeException(), isNull);
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/table_${name}_${w.toInt()}_${dark ? 'dark' : 'light'}.png'),
          );
        });
      });
    }
  }

  for (final rtl in [false, true]) {
    testWidgets('mixed 390x844 dark ${rtl ? 'AR' : 'EN'} app direction', (t) async {
      t.view.physicalSize = const Size(390 * 2, 844 * 2);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_host(_para7, dark: true, rtl: rtl));
      await t.pump();
      expect(t.takeException(), isNull);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/md_mixed_dark_390x844_${rtl ? 'ar' : 'en'}.png'),
      );
    });
  }

  for (final dark in [false, true]) {
    for (final name in ['en', 'ar']) {
      testWidgets('table toolbar 390x844 $name ${dark ? 'dark' : 'light'}', (t) async {
        t.view.physicalSize = const Size(390 * 2, 844 * 2);
        t.view.devicePixelRatio = 2;
        addTearDown(t.view.reset);
        await t.pumpWidget(_host(docs[name]!, dark: dark, rtl: name == 'ar', saved: []));
        await t.pump();
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('goldens/table_toolbar_${name}_390x844_${dark ? 'dark' : 'light'}.png'),
        );
      });
    }
  }

  group('table toolbar', () {
    testWidgets('copy puts escaped Markdown on the clipboard and notifies', (t) async {
      String? clip;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (c) async {
        if (c.method == 'Clipboard.setData') clip = (c.arguments as Map)['text'] as String;
        return null;
      });
      addTearDown(() => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, null));
      await t.pumpWidget(_host('| a | b |\n|---|---|\n| x\\|y | 1 |\n', dark: false, saved: []));
      await t.tap(find.byTooltip('Copy Markdown'));
      await t.pump();
      expect(clip, r'| a | b |' '\n' r'| --- | --- |' '\n' r'| x\|y | 1 |');
      expect(find.text('Markdown table copied'), findsOneWidget);
    });
    test('markdown + csv builders', () {
      expect(
        buildMarkdownTableText([['a', 'b|c'], ['1', 'l1\nl2']]),
        '| a | b\\|c |\n| --- | --- |\n| 1 | l1<br>l2 |',
      );
      final csv = buildCsvTableText([['n', 'v'], ['=SUM(A1)', 'a,"b"']]);
      expect(csv, startsWith('\uFEFF'));
      expect(csv, contains("'=SUM(A1)"));
      expect(csv, contains('"a,""b"""'));
    });
    testWidgets('download passes table.csv with BOM; hidden without host hook', (t) async {
      final saved = <(String, String)>[];
      await t.pumpWidget(_host(_ar, dark: false, rtl: true, saved: saved));
      await t.tap(find.byTooltip('تنزيل CSV'));
      await t.pump();
      expect(saved.single.$1, 'table.csv');
      expect(saved.single.$2, startsWith('\uFEFF'));
      await t.pumpWidget(_host(_en, dark: false));
      await t.pump();
      expect(find.byTooltip('Download CSV'), findsNothing);
      expect(find.byTooltip('Copy Markdown'), findsOneWidget);
    });
    testWidgets('44px hit areas, ar labels, toolbar mirrors in RTL', (t) async {
      await t.pumpWidget(_host(_ar, dark: false, rtl: true, saved: []));
      for (final tip in ['نسخ Markdown', 'تنزيل CSV', 'تبديل التفاف الخلايا', 'معاينة الجدول']) {
        final sz = t.getSize(find.descendant(of: find.byTooltip(tip), matching: find.byType(SizedBox)).first);
        expect(sz.width >= 44 && sz.height >= 44, isTrue, reason: tip);
      }
      expect(t.getCenter(find.byTooltip('نسخ Markdown')).dx < 400, isTrue);
      await t.pumpWidget(_host(_en, dark: false, saved: []));
      expect(t.getCenter(find.byTooltip('Copy Markdown')).dx > 400, isTrue);
    });
    testWidgets('wrap toggle: off makes the long row one line', (t) async {
      await t.pumpWidget(_host(_en, dark: false, saved: []));
      final f = find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText().startsWith('Failed:'));
      final wrapped = t.getSize(f).height;
      await t.tap(find.byTooltip('Toggle cell wrap'));
      await t.pump();
      expect(t.getSize(f).height < wrapped, isTrue);
    });
    testWidgets('preview opens full screen with the table', (t) async {
      await t.pumpWidget(_host(_en, dark: false, saved: []));
      await t.tap(find.byTooltip('Preview table'));
      await t.pumpAndSettle();
      expect(find.text('Table preview'), findsOneWidget);
      await t.tap(find.byTooltip('Close'));
      await t.pumpAndSettle();
      expect(find.text('Table preview'), findsNothing);
    });
  });

  group('table rules', () {
    // first RenderParagraph holding [needle]
    Directionality dirOf(WidgetTester t, String needle) => t.widget<Directionality>(
      find.ancestor(
        of: find.byWidgetPredicate(
          (w) => w is RichText && stripBidiControls(w.text.toPlainText()).contains(needle),
        ),
        matching: find.byType(Directionality),
      ).first,
    );

    testWidgets('arabic table: columns mirror (first column on the right)', (t) async {
      await t.pumpWidget(_host(_ar, dark: false));
      final first = t.getTopRight(find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText() == 'الأداة'));
      final last = t.getTopRight(find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText() == 'المدة'));
      expect(first.dx > last.dx, isTrue);
    });
    testWidgets('english table: first column on the left', (t) async {
      await t.pumpWidget(_host(_en, dark: false));
      final first = t.getTopLeft(find.text('Tool'));
      final last = t.getTopLeft(find.text('Duration'));
      expect(first.dx < last.dx, isTrue);
    });
    testWidgets('same rules: AR table with :--- aligns to start edge (right)', (t) async {
      await t.pumpWidget(_host('| الأداة | ب |\n|:---|---:|\n| أ | ج |\n', dark: false));
      final cell = t.getTopRight(find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText() == 'الأداة'));
      final box = t.getRect(find.byType(Table));
      expect((box.right - cell.dx) < 20, isTrue, reason: 'start of RTL table is its right edge');
    });
    testWidgets('mixed cells: per-cell direction, numbers isolated', (t) async {
      await t.pumpWidget(_host(_mixed, dark: false));
      expect(dirOf(t, 'ملف').textDirection, TextDirection.rtl);
      expect(dirOf(t, 'Bash').textDirection, TextDirection.ltr);
      final txt = t.widget<RichText>(find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText().contains('98'))).text.toPlainText();
      expect(txt, contains('${lri}98%$pdi'));
    });
    testWidgets('wide table scrolls horizontally, no overflow', (t) async {
      t.view.physicalSize = const Size(390 * 2, 600 * 2);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_host('| a | b | c | d | e |\n|---|---|---|---|---|\n| ${'x' * 60} | ${'y' * 60} | 3 | 4 | 5 |\n', dark: true));
      expect(t.takeException(), isNull);
      expect(find.byType(SingleChildScrollView), findsWidgets);
    });
    testWidgets('long cell text wraps (row taller than one line)', (t) async {
      await t.pumpWidget(_host(_en, dark: false));
      final h = t.getSize(find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText().startsWith('Failed:'))).height;
      final one = t.getSize(find.text('Done')).height;
      expect(h, greaterThan(one * 1.5), reason: 'h=$h one=$one');
    });
    testWidgets('rounded outer container', (t) async {
      await t.pumpWidget(_host(_en, dark: false));
      final c = t.widgetList<DecoratedBox>(find.byType(DecoratedBox)).where((c) {
        final d = c.decoration;
        return d is BoxDecoration && d.borderRadius == BorderRadius.circular(12) && d.border != null;
      });
      expect(c, isNotEmpty);
    });
  });
}
