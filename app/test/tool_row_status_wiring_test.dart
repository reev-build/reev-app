// The wire status of a tool call must survive into the pane's payload, so a
// call reported cancelled can render as Stopped. Before this, the skeleton
// dropped status entirely and adaptToolRow had nothing to read: a stopped
// call was indistinguishable from a success. (The liveness patch's settle is
// one producer of a cancelled status - it rewrites a finished turn's stale
// running rows - and this test feeds the status straight off the wire so the
// wiring is pinned whether or not that patch is in the tree.)
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

void main() {
  test('a cancelled call carries its status into the payload', () {
    final c = controller();
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: [
          {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'completedInterrupted'},
          {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'go', 'turnId': 't1'},
          {
            'rowId': 3,
            'kind': 'toolCall',
            'toolName': 'Bash',
            'status': 'cancelled',
            'turnId': 't1'
          },
        ], totalCount: 3),
        rest: {
          'control': {'canStop': false},
        },
      ),
    ));
    final group = c.state.value.rows.whereType<WorkedForRow>().single;
    final call = group.items.whereType<ToolCallRow>().single;
    // The card's status comes from the payload and from nothing else.
    expect(call.running, isFalse);
    expect(call.payload['status'], 'cancelled');
    c.dispose();
  });
}
