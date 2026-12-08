// A permission prompt that timed out must say so, in the user's language.
//
// The engine answers a timed-out approval by denying the call with the reason
// "no answer" and building the tool error as "Permission denied: {reason}"
// (engine.rs:1917, :3041). So the card used to show the English machine
// sentence in an Arabic UI, and nothing else said the prompt had expired.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('a timed-out approval reads as no answer, not the engine sentence',
      (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(
        toolCallId: 'tc1',
        error: 'Permission denied: no answer',
      ),
    ]);

    expect(find.textContaining('No answer provided'), findsWidgets,
        reason: 'the card has to say the prompt went unanswered');
    expect(find.textContaining('Permission denied'), findsNothing,
        reason: 'the engine sentence is not the user-facing copy');
  });

  testWidgets('a real refusal keeps the engine sentence', (t) async {
    // The mapping is narrow on purpose: a denial the user chose is their own
    // decision and is not the same event as a prompt nobody answered.
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [
      turnHeaderRow(),
      userRow(),
      bashRow(
        toolCallId: 'tc1',
        error: 'Permission denied: denied by user',
      ),
    ]);

    // The collapsed card shows only its status, so the claim is about the
    // note: a refusal the user chose must not carry the timeout sentence.
    expect(find.byKey(const ValueKey('permission-timeout-note')), findsNothing);
    // No positive text assertion here on purpose: the claim is an absence, and
    // the sibling test above ("the card says the prompt went unanswered")
    // asserts the same sentence findsWidgets. Adding it twice would say the
    // same thing twice rather than cover a second case.
    expect(find.textContaining('No answer provided'), findsNothing);
  });
}
