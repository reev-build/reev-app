// The edit, fork and retry controls are gated on a capability the transport
// interface already models - `CommandTransport`, the ability to send a
// command - rather than on a type check for one concrete implementation.
//
// The defect this pins: the screen used to build those callbacks only when the
// transport was a ReevWsConversationTransport. No test could reach the
// positive path without faking a concrete class, and a second transport
// implementation would have lost the pencil, the fork control and retry with
// every test still green.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/user_edit_row.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/frame_transport.dart';
import 'support/session_harness.dart';

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('with the capability, the pencil opens the editor and the fork '
      'control is offered', (t) async {
    phoneWindow(t);
    final h = await mountSession(t, commands: true);
    await h.show(t, [turnHeaderRow(), userRow(text: 'run it'), answerRow()]);

    await t.tap(find.byIcon(Icons.edit_outlined));
    await t.pump();
    expect(find.byType(UserEditRow), findsOneWidget,
        reason: 'the pencil is live when the transport can send the command');

    expect(find.byIcon(Icons.call_split), findsOneWidget,
        reason: 'the fork control exists only when the host can fork');
  });

  testWidgets('without the capability, the pencil is inert and the fork '
      'control is absent', (t) async {
    phoneWindow(t);
    final h = await mountSession(t);
    await h.show(t, [turnHeaderRow(), userRow(text: 'run it'), answerRow()]);

    await t.tap(find.byIcon(Icons.edit_outlined));
    await t.pump();
    expect(find.byType(UserEditRow), findsNothing,
        reason: 'a transport that cannot send the command must not offer it');

    expect(find.byIcon(Icons.call_split), findsNothing);
  });

  test('the real websocket transport is a command transport', () {
    // Pinned so the one implementation that has it cannot lose it silently:
    // every control above disappears if this stops being true.
    final t = ReevWsConversationTransport(
      ReevWsClient(
        ReevWsConfig(
          uri: Uri.parse('wss://example.invalid/ws'),
          token: 't',
          clientId: 'c',
        ),
        connector: (uri, headers) =>
            throw StateError('offline test transport'),
      ),
    );
    expect(t, isA<CommandTransport>());
  });
}
