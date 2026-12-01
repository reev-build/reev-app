import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

Widget app(Widget w, {bool ar = false, bool dark = true}) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    home: Directionality(
        textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
        child: Scaffold(body: Align(alignment: Alignment.bottomCenter, child: w))));

void main() {
  setUpAll(loadTestFonts);
  const en = ToolStrings('en');
  Widget prompt(void Function(int, String?) f, {ToolStrings l = en}) => Padding(
      padding: const EdgeInsets.all(8),
      child: PermissionPrompt(
          options: PermissionPrompt.standard(l),
          l10n: l,
          fileName: 'app.py',
          dir: '/tmp/ws/demo/',
          added: 1,
          removed: 1,
          onConfirm: f));

  testWidgets('select, keyboard, confirm', (t) async {
    int? idx;
    String? txt;
    await t.pumpWidget(app(prompt((i, s) {
      idx = i;
      txt = s;
    })));
    await t.tap(find.text('Confirm'));
    expect(idx, 0);
    await t.tap(find.textContaining('Full access'));
    await t.pumpAndSettle();
    await t.tap(find.text('Confirm'));
    expect(idx, 2);
    // free text option: confirm disabled until typed
    await t.tap(find.byType(TextField));
    await t.pumpAndSettle();
    idx = null;
    await t.tap(find.text('Confirm'));
    expect(idx, isNull);
    await t.enterText(find.byType(TextField), 'do X');
    await t.pumpAndSettle();
    await t.tap(find.text('Confirm'));
    expect(idx, 4);
    expect(txt, 'do X');
  });

  testWidgets('hit areas >= 44 and radio semantics', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(app(prompt((_, __) {})));
    for (var i = 0; i < 4; i++) {
      final f = find.ancestor(
          of: find.textContaining(PermissionPrompt.standard(en)[i].label),
          matching: find.byType(InkWell));
      expect(t.getSize(f.first).height, greaterThanOrEqualTo(44));
    }
    expect(find.bySemanticsLabel(RegExp(r'^1\. Allow')), findsOneWidget);
    h.dispose();
  });

  for (final w in [390.0, 412.0, 430.0]) {
    for (final ar in [false, true]) {
      testWidgets('golden $w ${ar ? 'ar' : 'en'}', (t) async {
        await t.binding.setSurfaceSize(Size(w, 520));
        addTearDown(() => t.binding.setSurfaceSize(null));
        final l = ToolStrings(ar ? 'ar' : 'en');
        await t.pumpWidget(RepaintBoundary(
            key: const ValueKey('p'),
            child: app(prompt((_, __) {}, l: l), ar: ar)));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        await expectLater(find.byKey(const ValueKey('p')),
            matchesGoldenFile('goldens/permission_${w.toInt()}_${ar ? 'ar' : 'en'}.png'));
      });
    }
  }
}
