import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input,
        {Map<String, Object?>? extra}) =>
    ToolCallRow.fromJson({
      'toolCallId': id,
      'toolName': tool,
      'status': status,
      'input': input,
      ...?extra,
    });

Widget host(Widget child, {bool ar = false}) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Directionality(
        textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
        child: Scaffold(
            body: Padding(padding: const EdgeInsets.all(16), child: child))));

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();

  List<ToolCard> cards(ToolContext ctx) => [
        ToolCard(l10n: stringsFor('en'), 
            id: 'run',
            spec: reg.build(r('run', 'Bash', 'running', {'command': 'flutter test'}), ctx)),
        ToolCard(l10n: stringsFor('en'), 
            id: 'done',
            spec: reg.build(
                r('done', 'Bash', 'success', {'command': 'flutter test'},
                    extra: {'output': {'text': 'ok'}}),
                ctx)),
        ToolCard(l10n: stringsFor('en'), 
            id: 'fail',
            spec: reg.build(
                r('fail', 'Read', 'error', {'file_path': '/ws/lib/main.dart'},
                    extra: {'error': {'code': 'E', 'message': 'not found'}}),
                ctx)),
        ToolCard(l10n: stringsFor('en'), 
            id: 'stop',
            spec: reg.build(r('stop', 'Grep', 'cancelled', {'pattern': 'foo'}), ctx)),
      ];

  testWidgets('rows have no border, fill or pill; only text rows', (t) async {
    await t.pumpWidget(host(Column(children: cards(const ToolContext(workspacePath: '/ws')))));
    await t.pump(const Duration(milliseconds: 100));
    // ToolLayout draws the status word inline (ToolLayout.tsx:241-290 @82a618d4); it is
    // not the generic ToolHeader badge, so no box in the card is exempt.
    // The row itself draws no box. The body panel of an open card is a
    // different surface, so only the header that owns the row is scanned.
    final boxes = <DecoratedBox>[];
    for (final card in find.byType(ToolCard).evaluate()) {
      final header = find
          .descendant(
              of: find.byWidget(card.widget), matching: find.byType(InkWell))
          .first;
      boxes.addAll(find
          .descendant(of: header, matching: find.byType(DecoratedBox))
          .evaluate()
          .where((e) => find
              .ancestor(of: find.byWidget(e.widget), matching: find.byType(FileExtIcon))
              .evaluate()
              .isEmpty)
          .map((e) => e.widget as DecoratedBox));
    }
    for (final w in boxes) {
      final d = w.decoration;
      if (d is BoxDecoration) {
        expect(d.border, isNull);
        expect(d.color, isNull);
      }
    }
    expect(find.byType(BackdropFilter), findsNothing);
    expect(find.byType(ReevButton), findsNothing);
  });

  test('shimmer keyframes: dip enters at 25% of half-cycle, rests after 50%', () {
    expect(ShimmerMaskProbe.position(0), 1);
    expect(ShimmerMaskProbe.position(0.25), 0.5);
    expect(ShimmerMaskProbe.position(0.5), 0);
    expect(ShimmerMaskProbe.position(0.9), 0);
  });

  testWidgets('only the running row animates', (t) async {
    await t.pumpWidget(host(Column(children: cards(const ToolContext(workspacePath: '/ws')))));
    // An open body fades its overflow with its own ShaderMask, so the rule is
    // asserted on the shimmer itself: one running mask, whatever is open.
    final shimmering = find.byWidgetPredicate((w) => w is ShimmerMask && w.running);
    expect(shimmering, findsOneWidget);
    await t.pump(const Duration(seconds: 1));
    expect(shimmering, findsOneWidget);
  });

  for (final w in [390.0, 412.0, 430.0]) {
    for (final ar in [false, true]) {
      testWidgets('golden rows $w ${ar ? 'ar' : 'en'}', (t) async {
        await t.binding.setSurfaceSize(Size(w, 300));
        addTearDown(() => t.binding.setSurfaceSize(null));
        final ctx = ToolContext(
            workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
        // The host scrolls; the card list is a Column. The surface stays the
        // real phone height, so a row that cannot fit is still reported.
        await t.pumpWidget(host(
            SingleChildScrollView(
                child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: cards(ctx))),
            ar: ar));
        await t.pump(const Duration(milliseconds: 1500));
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/rows_${w.toInt()}_${ar ? 'ar' : 'en'}.png'));
      });
    }
  }
}
