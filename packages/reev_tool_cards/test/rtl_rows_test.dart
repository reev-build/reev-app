import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input) =>
    ToolCallRow.fromJson(
        {'toolCallId': id, 'toolName': tool, 'status': status, 'input': input});

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  for (final ar in [false, true]) {
    for (final w in [320.0, 390.0]) {
      testWidgets('detailed rows ${ar ? 'ar' : 'en'} $w at 2.0x text scale: no overflow',
          (t) async {
        await t.binding.setSurfaceSize(Size(w, 360));
        addTearDown(() => t.binding.setSurfaceSize(null));
        final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
        await t.pumpWidget(MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: ReevTheme.zaiDark(),
            builder: (c, child) => MediaQuery(
                data: MediaQuery.of(c).copyWith(textScaler: const TextScaler.linear(2.0)),
                child: child!),
            home: Directionality(
                textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
                child: Scaffold(
                    body: ToolRowList(nameOnly: false, rows: [
                  r('1', 'Read', 'success', {'file_path': '/ws/src/app.ts'}),
                  r('2', 'Bash', 'success', {'command': 'flutter test --update-goldens'}),
                  r('3', 'Edit', 'success',
                      {'file_path': '/ws/lib/a.dart', 'old_string': 'a', 'new_string': 'b'}),
                ], registry: reg, ctx: ctx)))));
        await t.pump(const Duration(milliseconds: 100));
        expect(t.takeException(), isNull);
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/rtl_detailed_${w.toInt()}_${ar ? 'ar' : 'en'}.png'));
      });
    }
  }

  // Direction handling is structural, so it is asserted rather than left to a
  // frame: a chevron is chosen by direction and the turn follows the same
  // direction, and no Transform mirroring is used anywhere.
  Widget card(TextDirection dir, String locale, ToolCallRow row) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Directionality(
          textDirection: dir,
          child: Scaffold(
              body: SizedBox(
                  width: 360,
                  child: ToolCard(
                      id: row.toolCallId,
                      spec: reg.build(row, ToolContext(
                          workspacePath: '/ws', l10n: ToolStrings(locale))))))));

  final bash = r('b1', 'Bash', 'success', {'command': 'flutter test'});

  Finder chevron() => find.byWidgetPredicate((w) =>
      w is Icon &&
      (w.icon == Icons.chevron_right || w.icon == Icons.chevron_left));

  double turnsOf(WidgetTester t) => t
      .widget<AnimatedRotation>(find.ancestor(
          of: chevron(), matching: find.byType(AnimatedRotation)))
      .turns;

  for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
    final name = dir == TextDirection.ltr ? 'en' : 'ar';
    testWidgets('$name: closed chevron points along the reading direction',
        (t) async {
      await t.pumpWidget(card(dir, name, bash));
      await t.pump(const Duration(milliseconds: 250));
      // chevron_right in both directions: Icon mirrors it for right-to-left
      // layouts itself (IconData.matchTextDirection), so choosing
      // chevron_left by hand would draw a right-pointing chevron in Arabic.
      expect(t.widget<Icon>(chevron()).icon, Icons.chevron_right);
      expect(Icons.chevron_right.matchTextDirection, isTrue);
      expect(turnsOf(t), 0);
    });

    testWidgets('$name: open chevron points down', (t) async {
      await t.pumpWidget(card(dir, name, bash));
      await t.tap(find.text('flutter test'));
      await t.pump(const Duration(milliseconds: 250));
      // Down is clockwise from the closed chevron in a left-to-right layout
      // and counter-clockwise in a right-to-left one. Mirroring the icon and
      // then turning it clockwise is what pointed it up in Arabic.
      expect(turnsOf(t), dir == TextDirection.ltr ? 0.25 : -0.25);
    });
  }

  testWidgets('the turn group header mirrors the same way', (t) async {
    await t.pumpWidget(MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ReevTheme.zaiDark(),
        home: Directionality(
            textDirection: TextDirection.rtl,
            child: Scaffold(
                body: SizedBox(
                    width: 360,
                    child: TurnGroupHeader(
                        state: TurnState.workedNoDuration,
                        duration: const Duration(seconds: 9),
                        toolCount: 2,
                        l10n: ToolStrings('ar'),
                        child: const SizedBox(height: 1)))))));
    await t.pump(const Duration(milliseconds: 250));
    expect(t.widget<Icon>(chevron()).icon, Icons.chevron_right);
    await t.tap(find.byKey(const Key('worked-for')));
    await t.pump(const Duration(milliseconds: 250));
    expect(turnsOf(t), -0.25);
  });

  // A card title is user-visible text: it comes from the catalog, so the same
  // row reads Arabic in Arabic. A literal here cannot be translated at all.
  testWidgets('a card title comes from the catalog, not a literal', (t) async {
    final running =
        r('w1', 'SaveWorkflow', 'running', {'name': 'nightly'});
    expect(reg.build(running, const ToolContext(workspacePath: '/ws')).kindLabel,
        'Validating workflow');
    expect(
        reg
            .build(running,
                const ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar')))
            .kindLabel,
        'جارٍ التحقق من سير العمل');
  });
}
