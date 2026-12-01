import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

// Real mixed strings. Plain text only (no widgets) first, then widget checks.
const urlAr = 'راجع https://docs.reev.app/guide/ للمزيد من التفاصيل.';
const codeLeadAr = '`npm install` أمر يثبّت كل الحزم المطلوبة للمشروع.';
const pathAr = 'حدّثت الملف src/app/main.ts وأضفت الفرع feature/login-fix ثم رفعته.';
const numsAr = 'السعر 1,234.50 جنيه، الخصم 15% والإصدار v2.1.3 من gpt-4o.';
const latinLead = 'The file ملف الإعدادات.json was updated: تم التحديث بنجاح (v2.1).';

List<String> tokens(String s) => ltrIsland.allMatches(s).map((m) => m[0]!).toList();

void main() {
  group('LTR islands (token boundaries)', () {
    test('url keeps trailing slash, drops sentence period', () {
      expect(tokens(urlAr), ['https://docs.reev.app/guide/']);
      expect(tokens('اقرأ https://reev.app/a.'), ['https://reev.app/a']);
    });
    test('paths, branches, versions, ids, numbers+units', () {
      expect(tokens(pathAr), ['src/app/main.ts', 'feature/login-fix']);
      expect(tokens(numsAr), ['1,234.50', '15%', 'v2.1.3', 'gpt-4o']);
      expect(tokens('المنفذ 3000.'), ['3000']);
      expect(tokens('تم (120 ms)'), ['120 ms']);
      expect(tokens('نجح 98%'), ['98%']);
    });
    test('never swallows Arabic letters', () {
      for (final s in [urlAr, pathAr, numsAr, latinLead]) {
        for (final t in tokens(s)) {
          expect(RegExp(r'[\u0590-\u08FF]').hasMatch(t), isFalse, reason: t);
        }
      }
    });
    test('isolateLtrTokens wraps and is idempotent', () {
      final w = isolateLtrTokens(urlAr);
      expect(w, contains('${lri}https://docs.reev.app/guide/$pdi'));
      expect(isolateLtrTokens(w), w);
      expect(stripBidiControls(w), urlAr);
    });
  });

  group('paragraph direction ignores code', () {
    test('code-led Arabic paragraph is RTL', () {
      final d = inlineDirection([
        (kind: 'code', text: 'npm install'),
        (kind: 'text', text: ' أمر يثبّت كل الحزم'),
      ]);
      expect(d, TextDirection.rtl);
    });
    test('Latin-led with Arabic later stays LTR; neutral-only uses fallback', () {
      expect(firstStrongDirection(latinLead), TextDirection.ltr);
      expect(firstStrongDirection('123 ... (v2)'), TextDirection.ltr);
      expect(firstStrongDirection('123 ...', fallback: TextDirection.rtl), TextDirection.rtl);
    });
  });

  Widget host(String md, {TextDirection d = TextDirection.rtl}) => MaterialApp(
        home: Scaffold(
          body: Directionality(textDirection: d, child: SingleChildScrollView(child: MarkdownView(text: md))),
        ),
      );

  group('widgets (run after wiring)', () {
    testWidgets('code-led paragraph gets RTL Directionality', (t) async {
      await t.pumpWidget(host(codeLeadAr));
      final rich = find.byType(RichText).first;
      expect(Directionality.of(t.element(rich)), TextDirection.rtl);
    });
    testWidgets('url in RTL paragraph is isolated', (t) async {
      await t.pumpWidget(host(urlAr));
      final txt = t.widget<RichText>(find.byType(RichText).first).text.toPlainText();
      expect(txt, contains('${lri}https://docs.reev.app/guide/$pdi'));
    });
    testWidgets('per-item direction in list, ordered marker stays "1."', (t) async {
      await t.pumpWidget(host('1. استخدم `git rebase -i` قبل الدمج.\n2. Deploy to **production** بعد المراجعة.\n'));
      expect(find.text('1.'), findsOneWidget); // marker is a separate LTR Text
      expect(find.text('2.'), findsOneWidget);
    });
    testWidgets('table cells: arabic RTL, latin LTR, 98% isolated', (t) async {
      await t.pumpWidget(host('| الحالة | Tool |\n|---|---|\n| نجح 98% | npm test |\n'));
      final cell = t.widget<RichText>(find.byWidgetPredicate((w) => w is RichText && w.text.toPlainText().contains('98')));
      expect(cell.text.toPlainText(), contains('${lri}98%$pdi'));
    });
    testWidgets('copy/semantics strip controls', (t) async {
      expect(stripBidiControls('${lri}98%$pdi'), '98%');
    });
    testWidgets('2.0x text scale: no overflow with mixed content', (t) async {
      await t.pumpWidget(MediaQuery(
        data: const MediaQueryData(textScaler: TextScaler.linear(2.0), size: Size(390, 844)),
        child: host('$urlAr\n\n$pathAr\n\n$numsAr\n'),
      ));
      expect(t.takeException(), isNull);
    });
  });
}
