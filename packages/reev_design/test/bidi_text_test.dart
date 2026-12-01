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
}
