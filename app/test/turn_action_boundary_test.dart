// One assistant turn is one message group: the action row (copy, fork, anchor,
// timestamp) belongs at the end of the turn's answer, never between two blocks
// of the same turn.
//
// The 2:49 build drew it mid-turn: intro text, then copy/anchor/2:49 PM, then
// Explore and Terminal of the same turn continuing below it. The engine
// settles the open text row to `complete` when the next tool call starts
// (v4_bridge close_open on tool_input_start), so "complete" does not mean "the
// reply ended". The host's tail annotation decides where the bar may sit; these
// are the assertions for that decision, on a real session screen.
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

/// Every assistant action bar in the tree, counted by the anchor glyph the
/// assistant bar always draws (message_rows.dart ReevMessageActions: copy,
/// fork, anchor, timestamp). A user bubble's bar has no anchor, so this counts
/// assistant replies and nothing else.
final Finder actionBars = find.byIcon(Icons.anchor);

Row textRow(int rowId, String text, {String turnId = 't1'}) => {
      'rowId': rowId,
      'kind': 'assistantText',
      'text': text,
      'turnId': turnId,
      'state': 'complete',
    };

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('a turn whose text is followed by tools draws no action row '
      'between them', (t) async {
    // The screenshot's shape: text, then Explore/Terminal of the same turn.
    // A turn with no answer row keeps its group open, so the intro row really
    // is on screen and this is about what that row draws.
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      textRow(3, 'intro'),
      bashRow(toolCallId: 'tc1', rowId: 4),
    ]);

    expect(find.byKey(const ValueKey('worked-for')), findsOneWidget,
        reason: 'the turn has one work group');
    expect(find.byKey(const ValueKey('row-3')), findsOneWidget,
        reason: 'the open group builds its intro text');
    expect(actionBars, findsNothing,
        reason: 'the turn has no answer yet, so it has no action row');
  });

  testWidgets('a turn of text, tools and an answer draws one action row, on '
      'the answer', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      textRow(3, 'intro'),
      bashRow(toolCallId: 'tc1', rowId: 4, status: 'success'),
      textRow(5, 'done'),
    ]);

    expect(actionBars, findsOneWidget,
        reason: 'one turn, one action row, however many block kinds it has');
    expect(
      find.descendant(
          of: find.byKey(const ValueKey('row-5')), matching: actionBars),
      findsOneWidget,
      reason: 'the bar sits on the answer, the row the group left outside',
    );
  });

  testWidgets('a turn that stops at a tool call draws no action row',
      (t) async {
    // The other half of "sometimes": once the turn is over, the intro text is
    // complete for good, and the bar used to appear inside the open group.
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(state: 'completedSuccess'),
      userRow(),
      textRow(3, 'intro'),
      bashRow(toolCallId: 'tc1', rowId: 4, status: 'success'),
    ]);

    expect(find.byKey(const ValueKey('row-3')), findsOneWidget,
        reason: 'a turn with no answer row keeps its group open');
    expect(actionBars, findsNothing,
        reason: 'no answer row means no action row, not one mid-group');
  });

  testWidgets('a turn with a single text segment keeps its action row',
      (t) async {
    // The guard against over-correcting: the ordinary reply must keep its bar.
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(state: 'completedSuccess'),
      userRow(),
      textRow(3, 'done'),
    ]);

    expect(actionBars, findsOneWidget);
    expect(
      find.descendant(
          of: find.byKey(const ValueKey('row-3')), matching: actionBars),
      findsOneWidget,
    );
  });
}
