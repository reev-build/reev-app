// The protocol declares a state key the client used to reject outright.
//
// `resolvedInteraction` (frame.rs STATE_PATCH_KEYS, pushed at v4_bridge.rs:716)
// carries why a question ended when nobody answered it - the engine's own
// countdown resolved it - and is null for an answer a person gave, so a reason
// can never outlive the resolution it describes.
//
// The client's accepted-key set feeds isValidConversationFrame, which fails the
// WHOLE frame on an unknown key: so this was not a key silently ignored, it was
// a frame refused, and anything co-delivered in it went too. Both halves are
// pinned here: the frame validates, and the reason survives into the snapshot.
import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

Map<String, dynamic> frameWith(Object? resolved) => {
      'topic': 'conversation/s1',
      'subscriptionId': 'sub1',
      'fromSeq': 1,
      'toSeq': 2,
      'sentAt': 1000,
      'payload': {
        'kind': 'deltas',
        'deltas': [
          {
            'op': 'state.updated',
            'revision': 2,
            'patch': {'resolvedInteraction': resolved},
          },
        ],
      },
    };

ConversationSnapshot empty() => ConversationSnapshot(
      seq: 1,
      rows: const RowsWindow(window: [], totalCount: 0),
      rest: const {'revision': 1},
    );

void main() {
  test('a frame carrying the reason is accepted, not refused', () {
    expect(isValidConversationFrame(frameWith({'interactionId': 'r1', 'reason': 'auto-resolution'})),
        isTrue,
        reason: 'an unknown state key fails the whole frame, so this is the '
            'difference between a lost reason and a lost frame');
  });

  test('the reason survives into the snapshot', () {
    final f = frameWith({'interactionId': 'r1', 'reason': 'auto-resolution'});
    final d = ((f['payload'] as Map)['deltas'] as List).first as Map<String, dynamic>;
    final s = applyDelta(empty(), d);
    expect(s.rest['resolvedInteraction'],
        {'interactionId': 'r1', 'reason': 'auto-resolution'});
  });

  test('a null clears it, which is what an answer by a person sends', () {
    final f = frameWith(null);
    final d = ((f['payload'] as Map)['deltas'] as List).first as Map<String, dynamic>;
    final s = applyDelta(empty(), d);
    expect(s.rest.containsKey('resolvedInteraction'), isTrue);
    expect(s.rest['resolvedInteraction'], isNull,
        reason: 'key-level replacement: null replaces, it does not delete, and '
            'the pane can tell "cleared" from "never sent"');
  });
}
