import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input) =>
    ToolCallRow.fromJson(
        {'toolCallId': id, 'toolName': tool, 'status': status, 'input': input});

/// The direction the chevron at [icon] actually paints, measured from the frame
/// captured inside [captureKey] rather than from the IconData.
Future<AxisDirection> paintedChevron(
    WidgetTester t, Key captureKey, Finder icon) async {
  final box = t.getRect(icon).inflate(2);
  final origin = t.getTopLeft(find.byKey(captureKey));
  final boundary = t.renderObject<RenderRepaintBoundary>(find.byKey(captureKey));
  late ByteData frame;
  late int width;
  await t.runAsync(() async {
    final image = await boundary.toImage();
    frame = (await image.toByteData(format: ui.ImageByteFormat.rawRgba))!;
    width = image.width;
  });
  return glyphPointsIn(frame, width, box.shift(-origin));
}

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
                    // ToolRowList lays its rows out in a plain Column and the
                    // host is what scrolls, as the session screen does. The
                    // surface stays a real 360-wide phone: three open rows need
                    // 368px, and a harness that grows to fit would stop
                    // reporting that.
                    body: SingleChildScrollView(
                        child: ToolRowList(nameOnly: false, rows: [
                  r('1', 'Read', 'success', {'file_path': '/ws/src/app.ts'}),
                  r('2', 'Bash', 'success', {'command': 'flutter test --update-goldens'}),
                  r('3', 'Edit', 'success',
                      {'file_path': '/ws/lib/a.dart', 'old_string': 'a', 'new_string': 'b'}),
                ], registry: reg, ctx: ctx))))));
        await t.pump(const Duration(milliseconds: 100));
        // The cards arrive closed; open each one, because three open detailed
        // rows are what this measures for overflow. The tap goes to the header
        // that owns the chevron, and ensureVisible reaches a row that opening
        // the ones above it pushed past the fold.
        for (var k = 0; k < 3; k++) {
          final header = find
              .descendant(of: find.byType(ToolCard).at(k), matching: find.byType(InkWell))
              .first;
          await t.ensureVisible(header);
          await t.pump();
          await t.tap(header);
          // Settle the open animation and the tap's ink splash, which would
          // otherwise tint the frame this golden measures.
          await t.pumpAndSettle();
        }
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
                  child: ToolCard(l10n: stringsFor('en'), 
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
      // The card arrives closed, which is the state this asserts: no tap
      // first, so nothing here depends on a toggle working.
      // chevron_right in both directions: Icon mirrors it for right-to-left
      // layouts itself (IconData.matchTextDirection), so choosing
      // chevron_left by hand would draw a right-pointing chevron in Arabic.
      expect(t.widget<Icon>(chevron()).icon, Icons.chevron_right);
      expect(Icons.chevron_right.matchTextDirection, isTrue);
      expect(turnsOf(t), 0);
    });

    testWidgets('$name: open chevron points down', (t) async {
      await t.pumpWidget(card(dir, name, bash));
      await t.pump(const Duration(milliseconds: 250));
      // It arrives closed; open it, because the open chevron is the state
      // this asserts. Tap the header that owns the chevron, not a string:
      // once the card is open the command text also lives in the body.
      await t.tap(
          find.ancestor(of: chevron(), matching: find.byType(InkWell)).first);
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
    // Deliberate departure (2026-12-06): SaveWorkflow has its own card now and
    // takes the reference's kind words - save.saving / save.saved - instead of
    // the shared row's "Validating workflow" (save-workflow.tsx: kindLabel).
    expect(reg.build(running, const ToolContext(workspacePath: '/ws')).kindLabel,
        'Saving workflow');
    expect(
        reg
            .build(running,
                const ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar')))
            .kindLabel,
        'جارٍ حفظ مسار العمل');
  });

  // The details row names its closed chevron once and lets Icon mirror it. A
  // hand-picked chevron_left and a mirrored chevron_right both look correct to
  // a test on the constant, so this measures what is drawn. The en/ar pair in
  // one run is the control: a measurement stuck on one answer fails the other.
  testWidgets('the closed details chevron points along the reading direction',
      (t) async {
    await t.binding.setSurfaceSize(const Size(414, 700));
    addTearDown(() => t.binding.setSurfaceSize(null));
    final mcp = ToolCallRow.fromJson({
      'toolCallId': 'mcp-1',
      'toolName': 'mcp__plugin:acme:firebase__firebase_get_environment',
      'status': 'success',
      'input': {'project': 'demo'},
      'output': {
        'text': 'Production',
        'display': {
          'kind': 'mcp_tool',
          'serverName': 'plugin:acme:firebase',
          'toolName': 'firebase_get_environment',
          'description': 'Returns the active Firebase environment.',
        },
      },
    });
    for (final ar in [false, true]) {
      final l = ToolStrings(ar ? 'ar' : 'en');
      final spec = reg.build(mcp, ToolContext(workspacePath: '/ws', l10n: l));
      await t.pumpWidget(RepaintBoundary(
          key: const Key('mcp-capture'),
          child: MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: ReevTheme.zaiDark(),
              home: Directionality(
                  textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
                  child: Scaffold(
                      body: Padding(
                          padding: const EdgeInsets.all(12),
                          child: SizedBox(
                              width: 390,
                              child: SingleChildScrollView(
                                  child: McpBody(spec: spec, l: l)))))))));
      await t.pumpAndSettle();
      expect(find.text('Returns the active Firebase environment.'), findsNothing,
          reason: 'the closed chevron is the state under test');
      final painted = await paintedChevron(t, const Key('mcp-capture'),
          find.byKey(const ValueKey('mcp-details-chevron')));
      expect(painted, ar ? AxisDirection.left : AxisDirection.right,
          reason: 'the details row opens forwards, so the closed chevron '
              'points ${ar ? 'left' : 'right'} in ${ar ? 'Arabic' : 'English'}');
    }
  });
}
