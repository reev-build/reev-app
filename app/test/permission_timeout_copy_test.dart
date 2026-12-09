// Three ways a permission prompt can end, and three different things said.
//
// A prompt the user refused is his own decision and keeps the engine's words.
// A prompt that expired unanswered is nobody's decision: the engine stamps
// "permission.timeout" on it (DenyReason in engine.rs, copied onto the row by
// v4_bridge.rs:694), and the card has to say so in the app's language rather
// than borrow the denial's sentence or the elicitation catalog's "No answer
// provided". A stopped turn is a third thing again.
//
// The claim is the difference between the three, so the test mounts all three
// in one frame and reads each row's own subtree: a sentence that appeared
// everywhere would satisfy "the string is present" and prove nothing.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  // A row's claim is read from the subtree keyed on that row: the note is
  // drawn outside the card, and the card's own message only when expanded.
  Finder inRow(int rowId, Finder f) => find.descendant(
      of: find.byKey(ValueKey('tool.$rowId')), matching: f);

  testWidgets('a refusal, an expiry and a stop read as three different things',
      (t) async {
    final en = await ReevL10n.delegate.load(const Locale('en'));
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      // The three codes the engine's DenyReason puts on a refusal it made.
      bashRow(
        toolCallId: 'tc1',
        rowId: 3,
        errorCode: 'permission.denied',
        error: 'Permission denied: denied by user',
      ),
      bashRow(
        toolCallId: 'tc2',
        rowId: 4,
        errorCode: 'permission.timeout',
        error: 'Permission denied: no answer',
      ),
      bashRow(
        toolCallId: 'tc3',
        rowId: 5,
        errorCode: 'permission.cancelled',
        error: 'Permission denied: permission request cancelled',
      ),
    ]);

    // The expired prompt is the one that says the prompt expired, and it says
    // it without being expanded.
    expect(inRow(4, find.text(en.chatPermissionTimeoutNoAnswer)), findsWidgets,
        reason: 'the prompt that expired has to say so');
    expect(inRow(3, find.text(en.chatPermissionTimeoutNoAnswer)), findsNothing,
        reason: 'a refusal the user made is not an expiry');
    expect(inRow(5, find.text(en.chatPermissionTimeoutNoAnswer)), findsNothing,
        reason: 'a turn the user stopped is not an expiry either');

    expect(inRow(4, find.byKey(const ValueKey('permission-timeout-note'))),
        findsOneWidget);
    expect(inRow(3, find.byKey(const ValueKey('permission-timeout-note'))),
        findsNothing);
    expect(inRow(5, find.byKey(const ValueKey('permission-timeout-note'))),
        findsNothing);

    // The engine's English machine sentence is what the card would otherwise
    // show. On the expired row it is replaced; the other two keep the engine's
    // own words rather than borrowing this one's.
    expect(inRow(4, find.textContaining('Permission denied')), findsNothing,
        reason: 'the engine sentence is not the user-facing copy');
    expect(inRow(3, find.textContaining('expired')), findsNothing,
        reason: 'nothing relabels his own refusal as an expiry');
  });

  testWidgets('the same expiry speaks Arabic in an Arabic UI', (t) async {
    final en = await ReevL10n.delegate.load(const Locale('en'));
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    expect(ar.chatPermissionTimeoutNoAnswer,
        isNot(en.chatPermissionTimeoutNoAnswer),
        reason: 'both languages ship; neither falls back to the other');
    phoneWindow(t);
    final h = await mountSession(t, locale: const Locale('ar'));
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(
        toolCallId: 'tc1',
        errorCode: 'permission.timeout',
        error: 'Permission denied: no answer',
      ),
    ]);
    expect(inRow(3, find.text(ar.chatPermissionTimeoutNoAnswer)), findsWidgets,
        reason: 'an Arabic reader gets the sentence in Arabic');
    expect(inRow(3, find.text(en.chatPermissionTimeoutNoAnswer)), findsNothing,
        reason: 'and not the English one');
  });

  testWidgets('an engine that sent no code still gets the line', (t) async {
    // The bridge turns a missing code into "tool.failed" (v4_bridge.rs:694),
    // so the sentence fallback has to accept that value, not only null.
    final en = await ReevL10n.delegate.load(const Locale('en'));
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(
        toolCallId: 'tc1',
        errorCode: 'tool.failed',
        error: 'Permission denied: no answer',
      ),
    ]);
    expect(inRow(3, find.text(en.chatPermissionTimeoutNoAnswer)), findsWidgets,
        reason: 'an older engine sent the sentence and no code');
  });
}
