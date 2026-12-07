import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

const checklist = '# Refactor plan\n\n## Steps\n- [ ] Port the P0 renderers\n'
    '- [x] Add fixtures and widget tests\n- [ ] Ship the tgz\n';

const inlineMd = '# Plan\n\nRun `flutter test` before `git push`.\n\n**Ship it**\n';

const longMd = '# Refactor plan\n\nMove the tool cards to Flutter in small steps.\n\n'
    '## Steps\n- Port the P0 renderers\n- Add fixtures and widget tests\n'
    '- Match the original rows\n- Add glass and RTL\n\n## Risks\n'
    '- Fonts differ on device\n- Long diffs need clipping\n\n## Delivery\n'
    '- Ship the tgz after tests pass\n- Report gaps to the lead\n';

Widget app(Widget w) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
            body: SingleChildScrollView(
                child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Align(
                        alignment: Alignment.topCenter, child: w))))));

void main() {
  setUpAll(loadTestFonts);

  testWidgets('a checklist draws boxes, not the literal [ ]', (t) async {
    await t.binding.setSurfaceSize(const Size(390, 900));
    addTearDown(() => t.binding.setSurfaceSize(null));
    await t.pumpWidget(app(PlanCard(
        l10n: stringsFor('en'),
        markdown: checklist,
        planFilePath: '/ws/.plans/refactor.md',
        onOpenDetail: () {})));
    expect(find.textContaining('[ ]', findRichText: true), findsNothing);
    expect(find.textContaining('[x]', findRichText: true), findsNothing);
    expect(find.byIcon(Icons.check_box_outline_blank), findsNWidgets(2));
    expect(find.byIcon(Icons.check_box_outlined), findsOneWidget);
    // The item text survives the box.
    expect(find.textContaining('Port the P0 renderers', findRichText: true),
        findsOneWidget);
  });

  testWidgets('inline code and bold lose their markup', (t) async {
    await t.binding.setSurfaceSize(const Size(390, 900));
    addTearDown(() => t.binding.setSurfaceSize(null));
    await t.pumpWidget(app(PlanCard(
        l10n: stringsFor('en'),
        markdown: inlineMd,
        planFilePath: '/ws/.plans/refactor.md',
        onOpenDetail: () {})));
    expect(find.textContaining('`', findRichText: true), findsNothing);
    expect(find.textContaining('**', findRichText: true), findsNothing);
    expect(find.textContaining('flutter test', findRichText: true),
        findsOneWidget);
    expect(find.textContaining('Ship it', findRichText: true), findsOneWidget);
  });

  testWidgets('read-only: the whole plan, no dead pill', (t) async {
    await t.binding.setSurfaceSize(const Size(390, 1400));
    addTearDown(() => t.binding.setSurfaceSize(null));
    // Clipped form: what a card with somewhere to open draws.
    await t.pumpWidget(app(PlanCard(
        l10n: stringsFor('en'),
        markdown: longMd,
        planFilePath: '/ws/.plans/refactor.md',
        onOpenDetail: () {})));
    final clipped = t.getSize(find.byType(PlanCard)).height;
    expect(find.text('View full plan'), findsOneWidget);
    // Read-only form: nowhere to open, so nothing is cut.
    await t.pumpWidget(app(PlanCard(
        l10n: stringsFor('en'),
        markdown: longMd,
        planFilePath: '/ws/.plans/refactor.md',
        onOpenDetail: null)));
    final full = t.getSize(find.byType(PlanCard)).height;
    expect(find.text('View full plan'), findsNothing);
    expect(full, greaterThan(clipped + 40));
    // The last line of the plan is inside the drawn card.
    final last = find.textContaining('Report gaps to the lead', findRichText: true);
    expect(last, findsOneWidget);
    final box = t.getRect(find.byType(PlanCard));
    final lineRect = t.getRect(last);
    expect(lineRect.bottom, lessThanOrEqualTo(box.bottom));
  });
}
