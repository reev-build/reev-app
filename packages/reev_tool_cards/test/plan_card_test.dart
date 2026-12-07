import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

const md = '# Plan\n\nIntro text here.\n\n## Steps\n- Port the cards\n- Add tests\n- Ship tgz\n';

Widget app(Widget w, {bool ar = false}) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Directionality(
        textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
        child: Scaffold(
            body: Padding(padding: const EdgeInsets.all(12), child: Align(alignment: Alignment.topCenter, child: w)))));

const longMd = '# Refactor plan\n\nMove the tool cards to Flutter in small steps.\n\n## Steps\n- Port the P0 renderers\n- Add fixtures and widget tests\n- Match the original rows\n- Add glass and RTL\n\n## Risks\n- Fonts differ on device\n- Long diffs need clipping\n\n## Delivery\n- Ship the tgz after tests pass\n- Report gaps to the lead\n';

void main() {
  setUpAll(loadTestFonts);
  testWidgets('card tap and View full plan open detail; copy does not', (t) async {
    var opened = 0;
    String? clip;
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(SystemChannels.platform, (c) async {
      if (c.method == 'Clipboard.setData') clip = (c.arguments as Map)['text'] as String?;
      return null;
    });
    await t.pumpWidget(app(PlanCard(l10n: stringsFor('en'), 
        markdown: md, planFilePath: '/ws/.plans/refactor.md', onOpenDetail: () => opened++)));
    expect(find.text('refactor.md'), findsOneWidget);
    await t.tap(find.text('View full plan'));
    expect(opened, 1);
    await t.tap(find.byIcon(Icons.copy));
    await t.pump();
    expect(opened, 1);
    expect(clip, md);
    expect(find.byIcon(Icons.check), findsOneWidget);
    expect(find.byType(BackdropFilter), findsNothing);
    expect(t.getSize(find.ancestor(of: find.byIcon(Icons.check), matching: find.byType(SizedBox)).first).height, 44);
  });

  for (final ar in [false, true]) {
    testWidgets('golden ${ar ? 'ar' : 'en'}', (t) async {
      await t.binding.setSurfaceSize(const Size(390, 420));
      addTearDown(() => t.binding.setSurfaceSize(null));
      await t.pumpWidget(app(
          PlanCard(
              markdown: ar ? '# الخطة\n\nمقدمة قصيرة.\n\n## الخطوات\n- نقل البطاقات\n- إضافة الاختبارات\n- تسليم الحزمة\n' : longMd,
              planFilePath: '/ws/.plans/refactor.md',
              onOpenDetail: () {},
              l10n: ToolStrings(ar ? 'ar' : 'en')),
          ar: ar));
      await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/plan_card_${ar ? 'ar' : 'en'}.png'));
    });
  }

  testWidgets('the body is drawn by the markdown renderer the host passes', (t) async {
    String? got;
    await t.pumpWidget(app(PlanCard(
        markdown: '| a | b |\n| --- | --- |\n| 1 | 2 |\n',
        l10n: stringsFor('en'),
        markdownBuilder: (ctx, md, streaming) {
          got = md;
          return const Text('md-renderer', key: Key('md-stub'));
        })));
    expect(got, '| a | b |\n| --- | --- |\n| 1 | 2 |\n',
        reason: 'the whole plan is handed over, not the lines the card parsed');
    expect(find.byKey(const Key('md-stub')), findsOneWidget);
    expect(find.textContaining('| ---'), findsNothing,
        reason: 'the line loop must not also draw the table as plain text');
  });
}
