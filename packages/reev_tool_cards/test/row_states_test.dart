import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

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
        ToolCard(
            id: 'run',
            spec: reg.build(r('run', 'Bash', 'running', {'command': 'flutter test'}), ctx)),
        ToolCard(
            id: 'done',
            spec: reg.build(
                r('done', 'Bash', 'success', {'command': 'flutter test'},
                    extra: {'output': {'text': 'ok'}}),
                ctx)),
        ToolCard(
            id: 'fail',
            spec: reg.build(
                r('fail', 'Read', 'error', {'file_path': '/ws/lib/main.dart'},
                    extra: {'error': {'code': 'E', 'message': 'not found'}}),
                ctx)),
        ToolCard(
            id: 'stop',
            spec: reg.build(r('stop', 'Grep', 'cancelled', {'pattern': 'foo'}), ctx)),
      ];

  testWidgets('rows have no border, fill or pill; only text rows', (t) async {
    await t.pumpWidget(host(Column(children: cards(const ToolContext(workspacePath: '/ws')))));
    await t.pump(const Duration(milliseconds: 100));
    // One named exception, and only this one: the header status badge.
    // Reference: packages/ui/src/components/ai-elements/tool.tsx:69-73 returns a
    // Badge, and ui/badge.tsx gives it `rounded-full border border-transparent`
    // with variant secondary -> `bg-secondary text-secondary-foreground`. So the
    // reference does put a filled rounded box inside the card, in the header.
    // The rule below still holds for every row and every other box.
    final boxes = find
        .descendant(of: find.byType(ToolCard), matching: find.byType(DecoratedBox))
        .evaluate()
        .where((e) => find
            .ancestor(of: find.byWidget(e.widget), matching: find.byType(FileExtIcon))
            .evaluate()
            .isEmpty)
        .where((e) => find
            .ancestor(
                of: find.byWidget(e.widget),
                matching: find.byWidgetPredicate((w) =>
                    w.runtimeType.toString() == '_StatusBadge'))
            .evaluate()
            .isEmpty)
        .map((e) => e.widget as DecoratedBox);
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
    expect(find.byType(ShaderMask), findsOneWidget);
    await t.pump(const Duration(seconds: 1));
    expect(find.byType(ShaderMask), findsOneWidget);
  });

  for (final w in [390.0, 412.0, 430.0]) {
    for (final ar in [false, true]) {
      testWidgets('golden rows $w ${ar ? 'ar' : 'en'}', (t) async {
        await t.binding.setSurfaceSize(Size(w, 300));
        addTearDown(() => t.binding.setSurfaceSize(null));
        final ctx = ToolContext(
            workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
        await t.pumpWidget(host(Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: cards(ctx)), ar: ar));
        await t.pump(const Duration(milliseconds: 1500));
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/rows_${w.toInt()}_${ar ? 'ar' : 'en'}.png'));
      });
    }
  }
}
