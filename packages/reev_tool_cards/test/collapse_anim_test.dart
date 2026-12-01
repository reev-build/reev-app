import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  ToolCard card(ToolContext ctx) => ToolCard(
      id: 'b',
      spec: reg.build(
          ToolCallRow.fromJson({
            'toolCallId': 'b',
            'toolName': 'Edit',
            'status': 'success',
            'input': {
              'file_path': '/ws/lib/a.dart',
              'old_string': 'keep\nold',
              'new_string': 'keep\nnew1\nnew2'
            },
          }),
          ctx));
  Widget host(Widget c, {bool ar = false, bool reduce = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      builder: (ctx, child) => MediaQuery(
          data: MediaQuery.of(ctx).copyWith(disableAnimations: reduce), child: child!),
      home: Directionality(
          textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
          child: Scaffold(
              body: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Align(alignment: Alignment.topCenter, child: c)))));

  for (final ar in [false, true])
    testWidgets('expand/collapse frames ${ar ? 'ar' : 'en'}', (t) async {
      await t.binding.setSurfaceSize(const Size(390, 260));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
      await t.pumpWidget(host(card(ctx), ar: ar));
      double hh() => t.getSize(find.byType(ToolCollapsible)).height;
      final h0 = hh();
      await t.tap(find.byType(InkWell).first);
      var n = 0;
      final hs = <double>[];
      for (final ms in [0, 60, 80, 120]) {
        await t.pump(Duration(milliseconds: ms));
        hs.add(hh());
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/anim_toggle_${n++}_${ar ? 'ar' : 'en'}.png'));
      }
      await t.pumpAndSettle();
      final h1 = hh();
      expect(h1, isNot(h0));
      // a smooth transition passes through in-between heights (no jump)
      final lo = h0 < h1 ? h0 : h1, hi = h0 < h1 ? h1 : h0;
      expect(hs.any((h) => h > lo && h < hi), isTrue, reason: '$h0 $hs $h1');
    });

  testWidgets('reduced motion: instant open', (t) async {
    final ctx = ToolContext(workspacePath: '/ws');
    await t.pumpWidget(host(card(ctx), reduce: true));
    final h0 = t.getSize(find.byType(ToolCollapsible)).height;
    await t.tap(find.byType(InkWell).first);
    await t.pump();
    expect(t.getSize(find.byType(ToolCollapsible)).height, greaterThan(h0 + 20));
  });
}
