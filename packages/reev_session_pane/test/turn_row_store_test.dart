// A turn's tool rows have to keep their arrival order and the cards the reader
// opened across every rebuild of that turn.
//
// Both used to be re-derived on each build: the order came from whatever list
// the frame handed the group, and the pane's own path passed no open-state store
// at all, so an expanded body lived only in the card's State. A turn that grew a
// row mid-stream could therefore reorder the run, and a card the reader had
// closed could come back open.
//
// The cards are the shipped ones: _toolItems asks the host builder for every card
// (row_view.dart:832, :850), so this draws what the app draws. The shipped card
// carries its body behind a tap, so the reader opens it here the way they would
// on screen.

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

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
    // The shipped card carries its body behind a tap: closed until the reader
    // opens it, and only Bash has a body to open.
    expect(find.text('one'), findsNothing, reason: 'closed until opened');
    await t.tap(find.text('Bash'));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('one'), findsOneWidget, reason: 'opened by the reader');

    // The next frame lists the same two calls in the other order, the way a
    // re-derived list can.
    _set(c, _st(running: true, reversed: true));
    await t.pump(const Duration(milliseconds: 300));

    expect(find.text('one'), findsOneWidget,
        reason: 'the card the reader opened stays open across a rebuild');
    expect(t.getTopLeft(find.text('Bash')).dy,
        lessThan(t.getTopLeft(find.text('Read')).dy),
        reason: 'the run keeps the order the calls arrived in');
  });
}
