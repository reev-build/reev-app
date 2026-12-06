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

const _input =
    '{"task":"Post the standup summary to #eng","cron":"0 9 * * 1-5"}';
const _output = '{"automationId":"a1","title":"Weekday standup",'
    '"cronExpr":"0 9 * * 1-5","recurring":true}';

Future<void> _pump(WidgetTester t) async {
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
        return tc.ToolCard(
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
    await _pump(t);
    expect(find.byType(tc.AutomationCard), findsOneWidget);
    expect(find.text('Weekday standup'), findsOneWidget);
  });

  testWidgets('the composed automation row renders (frame)', (t) async {
    await _pump(t);
    await expectLater(find.byType(SessionPane),
        matchesGoldenFile(
            'goldens/automation_tail_composed_dark_360x800.png'));
  });
}
