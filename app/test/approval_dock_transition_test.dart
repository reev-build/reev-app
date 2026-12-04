import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// A permission request arrives mid-turn as a `state.updated` delta carrying
/// `pendingInteractions`. The pane swaps the composer for the approval dock on
/// that state change (reev_session_pane test 'composerBuilder replaces
/// composer; permission dock still wins'). A device run showed the card in the
/// accessibility tree while the pixels still had the running composer, so this
/// pins the controller half of the chain: the delta really does turn into a
/// dock prompt, and clearing it gives the composer slot back.
void main() {
  StateSessionController mounted() => StateSessionController(
        sessionId: 's1',
        loadOlderFn: () async {},
        stopFn: () async {},
      );

  Map<String, dynamic> ask() => {
        'interactionId': 'i1',
        'kind': 'permission',
        'createdAt': 1,
        'payload': {
          'kind': 'permission',
          'toolName': 'Bash',
          'reason': 'Run command: echo stability-check-1',
          'detail': {'command': 'echo stability-check-1'},
          'options': [
            {'optionId': 'a1', 'label': 'Allow once', 'kind': 'allowOnce'},
            {'optionId': 'd', 'label': 'Deny', 'kind': 'deny'},
          ],
        },
      };

  rs.ConversationSnapshot snap(int seq, List<Map<String, dynamic>> pending) =>
      rs.ConversationSnapshot(
        seq: seq,
        rest: {'revision': seq, 'pendingInteractions': pending},
      );

  test('a pending permission turns into a dock prompt', () {
    final c = mounted();
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: snap(1, const []),
    ));
    expect(c.state.value.permission, isNull);

    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: snap(2, [ask()]),
    ));
    expect(c.state.value.permission, isNotNull);
    expect(c.state.value.permission!.id, 'i1');
    expect(c.state.value.permission!.options.map((o) => o.id), ['a1', 'd']);
  });

  test('the request clearing gives the composer slot back', () {
    final c = mounted();
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: snap(2, [ask()]),
    ));
    expect(c.state.value.permission, isNotNull);

    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: snap(3, const []),
    ));
    expect(c.state.value.permission, isNull);
  });

  test('every delta carrying the prompt notifies the pane listener', () {
    final c = mounted();
    var notices = 0;
    c.state.addListener(() => notices++);
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: snap(1, const []),
    ));
    final before = notices;
    c.update(rs.ConversationState(
      status: rs.ConversationStatus.live,
      snapshot: snap(2, [ask()]),
    ));
    // The dock only paints if the ValueNotifier the pane builds on fired.
    expect(notices, greaterThan(before));
    expect(c.state.value.permission, isNotNull);
  });
}
