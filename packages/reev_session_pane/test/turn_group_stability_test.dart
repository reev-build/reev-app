// The work group must not fold and re-open on its own. Two rebuild paths used
// to discard its open state: the group was keyed on `running` (which flips
// between tool rounds), and the header kept its own copy of the open flag.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import 'support/shipped_rows.dart';

SessionPaneState _st({required bool running, bool extraTool = false}) =>
    SessionPaneState(
      title: 't',
      modelLabel: 'm',
      rows: [
        const UserInputRow('u1', text: 'go'),
        WorkedForRow('w1', seconds: 6, running: running, items: [
          const ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
          if (extraTool)
            const ToolCallRow('t2', toolName: 'Bash', payload: {'command': 'ls'}),
        ]),
        const AssistantTextRow('a1', markdown: 'final answer', timeLabel: '01:00 PM'),
      ],
    );

Future<FixtureController> _pump(WidgetTester t, SessionPaneState st) async {
  t.view.physicalSize = const Size(360, 800);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
  final c = FixtureController(st);
  await t.pumpWidget(MaterialApp(
    theme: ReevTheme.zaiDark(),
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
  ));
  await t.pump(const Duration(milliseconds: 400));
  return c;
}

void _set(FixtureController c, SessionPaneState st) {
  (c.state as ValueNotifier<SessionPaneState>).value = st;
}

void main() {
  testWidgets('a running flip never re-opens a group the user closed',
      (t) async {
    final c = await _pump(t, _st(running: true));
// Which card is mounted, not only which words: the app's own card, the one
    // production draws, so a swap back to the shipped row's card fails here.
    expect(find.byType(tc.ToolCard), findsWidgets);
        expect(find.text('Read'), findsOneWidget, reason: 'open while running');

    // The user closes the group themselves.
    await t.tap(find.byKey(const Key('worked-for')));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsNothing);

    // A new tool row arrives: same turn, still running.
    _set(c, _st(running: true, extraTool: true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsNothing,
        reason: 'the user closed it; new rows must not reopen it');

    // The engine's running flag drops for a gap and comes back.
    _set(c, _st(running: false, extraTool: true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsNothing);
    _set(c, _st(running: true, extraTool: true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsNothing,
        reason: 'a stray running flip must not fold-then-expand the group');
  });

  testWidgets('the turn finishing collapses the group exactly once', (t) async {
    final c = await _pump(t, _st(running: true));
    expect(find.text('Read'), findsOneWidget);

    _set(c, _st(running: false));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Worked for'), findsOneWidget);
    expect(find.text('Read'), findsNothing, reason: 'collapsed on completion');

    // No automatic re-open on a later rebuild of the finished turn.
    _set(c, _st(running: false, extraTool: true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsNothing);

    // The user can still open it, and their choice survives a rebuild.
    await t.tap(find.byKey(const Key('worked-for')));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsOneWidget);
    _set(c, _st(running: false, extraTool: true));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Read'), findsOneWidget,
        reason: 'a user-opened finished group stays open across rebuilds');
  });
}
