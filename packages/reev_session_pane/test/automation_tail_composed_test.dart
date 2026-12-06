// The automation tail must reach the shipped app's path.
//
// The app supplies rowBuilder (session_screen.dart:1209), so rows are composed
// by the pane's _toolItems and drawn by the host's ToolCard. A tail supplied
// only by ToolRowList never draws there. This test builds the row through that
// same path - pane _toolItems -> host rowBuilder -> ToolCard - so a regression
// that puts the tail back behind the tree path fails here.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;
import 'package:reev_test_support/testing.dart';
import 'support/strings.dart';

const _input =
    '{"task":"Post the standup summary to #eng","cron":"0 9 * * 1-5"}';
const _output = '{"automationId":"a1","title":"Weekday standup",'
    '"cronExpr":"0 9 * * 1-5","recurring":true}';

/// Pumps the composed path in a named language. No default: a harness
/// that quietly supplies English would let every test below pass without
/// ever rendering Arabic.
Future<void> _pump(WidgetTester t, {required String language}) async {
  t.view.physicalSize = const Size(360, 800);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  final c = FixtureController(SessionPaneState(
    title: 't',
    modelLabel: 'm',
    rows: [
      const UserInputRow('u1', text: 'every weekday at 9'),
      const ToolCallRow('cron1',
          toolName: 'CronCreate',
          payload: {'input': _input, 'output': _output, 'status': 'done'}),
    ],
  ));
  final registry = tc.ToolRendererRegistry();
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    locale: Locale(language),
    // Without ar in supportedLocales the app falls back to en and the frame
    // is not Arabic at all - the failure the guard is meant to catch, one
    // level down in the harness.
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(
      controller: c,
      // The app's builder, in its essential shape: adapt the pane row, build
      // the spec, hand it to ToolCard (session_screen.dart:748).
      rowBuilder: (ctx, row, def) {
        // The app's builder draws every row type; this frame only needs the
        // tool card, and null keeps the pane's own rendering for the rest.
        if (row is! ToolCallRow) return null;
        final tctx = tc.ToolContext(
            l10n: tc.ToolStrings(Localizations.localeOf(ctx).languageCode));
        return tc.ToolCard(l10n: stringsFor(language), 
          key: ValueKey('tool.${row.id}'),
          id: row.id,
          spec: registry.build(adaptToolRow(row), tctx),
        );
      },
    ),
  ));
  await t.pump(const Duration(milliseconds: 300));
}

void main() {
  testWidgets('CronCreate draws its automation tail on the composed path',
      (t) async {
    await _pump(t, language: 'en');
    expect(find.byType(tc.AutomationCard), findsOneWidget);
    expect(find.text('Weekday standup'), findsOneWidget);
  });

  testWidgets('the composed automation tail speaks Arabic on the same path',
      (t) async {
    await _pump(t, language: 'ar');
    // Populated first: an absence or a direction assertion on an empty frame
    // proves nothing, so the card has to be there before anything is read.
    expect(find.byType(tc.AutomationCard), findsOneWidget);
    // The guard asserts the Arabic render: rtl, and a string only the Arabic
    // catalog can hold. Both labels below come from the card's own ToolStrings,
    // which is what the card used to drop on the way in.
    expectArabicRender(t, subject: find.byType(SessionPane),
        text: 'كل يوم عمل الساعة 9:00 ص');
    expect(find.text('الانتقال إلى المهام المجدولة'), findsOneWidget);
  });

  testWidgets('the composed automation row renders (frame)', (t) async {
    await _pump(t, language: 'en');
    await expectLater(find.byType(SessionPane),
        matchesGoldenFile(
            'goldens/automation_tail_composed_dark_360x800.png'));
  });
}
