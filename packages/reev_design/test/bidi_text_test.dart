import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  test('isolateLtrTokens wraps islands, is idempotent, strip restores', () {
    const s = 'افتح src/main.dart ثم v1.2.3';
    final w = isolateLtrTokens(s);
    expect(
      w,
      contains(
        '$lri'
        'src/main.dart'
        '$pdi',
      ),
    );
    expect(isolateLtrTokens(w), w);
    expect(stripBidiControls(w), s);
  });

  test('inlineDirection skips non-text runs', () {
    expect(
      inlineDirection([
        (kind: 'code', text: 'abc'),
        (kind: 'text', text: 'مرحبا'),
      ]),
      TextDirection.rtl,
    );
  });

  testWidgets('BidiText: own direction, start aligned, clean semantics', (
    t,
  ) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(
      const MaterialApp(
        home: Directionality(
          textDirection: TextDirection.ltr,
          child: BidiText('مرحبا file.json'),
        ),
      ),
    );
    final dir = t.widget<Directionality>(
      find.descendant(
        of: find.byType(BidiText),
        matching: find.byType(Directionality),
      ),
    );
    expect(dir.textDirection, TextDirection.rtl);
    expect(find.bySemanticsLabel('مرحبا file.json'), findsOneWidget);
    h.dispose();
  });

  test('firstStrongDirection skips weak/neutral Arabic-block characters', () {
    expect(
      firstStrongDirection('\u0661\u0662\u0663 issues'),
      TextDirection.ltr,
    );
    expect(
      firstStrongDirection('\u0661\u0662\u0663 \u0645\u0634\u0643\u0644\u0629'),
      TextDirection.rtl,
    );
    expect(firstStrongDirection('\u06F1\u06F2 abc'), TextDirection.ltr);
    expect(firstStrongDirection('\u061F\u060C\u061B abc'), TextDirection.ltr);
    expect(
      firstStrongDirection('\u061F \u0645\u0631\u062D\u0628\u0627'),
      TextDirection.rtl,
    );
    expect(firstStrongDirection('\u0661\u0662\u0663'), isNull);
    expect(firstStrongDirection('abc \u0645'), TextDirection.ltr);
  });
}
