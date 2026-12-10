// A turn's tool rows have to keep their arrival order and the cards the reader
// opened across every rebuild of that turn.
//
// Both used to be re-derived on each build: the order came from whatever list
// the frame handed the group, and the pane's own path passed no open-state store
// at all, so an expanded body lived only in the card's State. A turn that grew a
// row mid-stream could therefore reorder the run, and a card the reader had
// closed could come back open.
//
// What this mounts, exactly, because the difference is easy to misread as
// coverage of the app's card. The group is a row the controller invents, so the
// app's builder answers null for it and the pane's own row draws it - production
// for every synthesized row, and the same here. The cards inside it come from the
// host builder (_toolItems asks for each one, row_view.dart:832, :850), and in
// this harness that builder answers with the wire row, whose tool label is the
// raw tool name (reev_timeline_rows/lib/src/work_rows.dart:87) and whose body
// sits behind a tap. The app's own path draws a different widget for a tool
// call - reev_tool_cards' ToolCard, built through its registry, labelled with the
// kind label 'Terminal' for a shell call (reev_tool_cards/lib/src/spec.dart:32).
// This file mounts the app path (support/shipped_rows.dart passes the app's own
// toolRenderer), so the word in the finds below is 'Terminal'. The shipped row's
// own card for the same row still reads 'Bash' - neither is wrong, and neither
// should be changed to match the other: this test pins the store, not the app's
// card.

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import 'support/shipped_rows.dart';

const _bash = ToolCallRow('t1',
    toolName: 'Bash', payload: {'command': 'echo one', 'output': 'one'});
const _read = ToolCallRow('t2', toolName: 'Read', payload: {'path': 'b.dart'});

SessionPaneState _st({required bool running, bool reversed = false}) =>
    SessionPaneState(
      title: 't',
      modelLabel: 'm',
      rows: [
        const UserInputRow('u1', text: 'go'),
        WorkedForRow('w1', seconds: 6, running: running, items: [
          if (reversed) ...[_read, _bash] else ...[_bash, _read],
        ]),
        const AssistantTextRow('a1',
            markdown: 'final answer', timeLabel: '01:00 PM'),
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
  group('TurnRowStore', () {
    test('a known call keeps its position when the frame reorders', () {
      final s = TurnRowStore();
      expect(s.ordered(['t1', 't2'], (e) => e), ['t1', 't2']);
      expect(s.ordered(['t2', 't1'], (e) => e), ['t1', 't2'],
          reason: 'arrival order wins over the order the frame happens to list');
      expect(s.ordered(['t2', 't3', 't1'], (e) => e), ['t1', 't2', 't3'],
          reason: 'a new call is appended, never inserted before an old one');
      expect(s.order, ['t1', 't2', 't3']);
    });

    test('the expanded set is the store, so it outlives the widget', () {
      final s = TurnRowStore();
      s.open.set('t1', false);
      expect(s.open.get('t1'), isFalse);
    });
  });

  testWidgets('a mid-stream rebuild keeps the run in order and the card open',
      (t) async {
    final c = await _pump(t, _st(running: true));
    // The wire row's card carries its body behind a tap: closed until the reader
    // opens it, and only Bash has a body to open.
    expect(find.text('one'), findsNothing, reason: 'closed until opened');
    // The card here is the app's own (tc.ToolCard), which labels a shell call
    // 'Terminal' (reev_tool_cards spec.dart:32). The shipped row's own card
    // still reads 'Bash' (work_rows.dart:87) and 9cdbe278's note about the two
    // labels stands: neither is wrong. What changed is which card this file
    // mounts - the one production mounts.
    await t.tap(find.text('Terminal'));
    expect(find.byType(tc.ToolCard), findsWidgets,
        reason: 'the cards are the app card, the ones production mounts');
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('one'), findsOneWidget, reason: 'opened by the reader');

    // The next frame lists the same two calls in the other order, the way a
    // re-derived list can.
    _set(c, _st(running: true, reversed: true));
    await t.pump(const Duration(milliseconds: 300));

    expect(find.text('one'), findsOneWidget,
        reason: 'the card the reader opened stays open across a rebuild');
    // The card here is the app's own (tc.ToolCard), which labels a shell call
    // 'Terminal' (reev_tool_cards spec.dart:32). The shipped row's own card
    // still reads 'Bash' (work_rows.dart:87) and 9cdbe278's note about the two
    // labels stands: neither is wrong. What changed is which card this file
    // mounts - the one production mounts.
    expect(t.getTopLeft(find.text('Terminal')).dy,
        lessThan(t.getTopLeft(find.text('Read')).dy),
        reason: 'the run keeps the order the calls arrived in');
  });
}
