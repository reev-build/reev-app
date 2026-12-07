import 'package:flutter_test/flutter_test.dart';
import 'package:reev_state/reev_state.dart';

import 'package:reev_app/screens/state_session_controller.dart';

/// A queue item the engine admitted as a guide is a message steering the turn
/// that is already running, not a message waiting its turn. The reference pulls
/// those items out of the queue projection (pendingGuideProjection.ts:19 @82a618d4), so
/// they must not be counted, ordered or drawn as queued input.
///
/// The fixtures carry the contract shape - `delivery: {admitted: "guide"}` from
/// zcode-protocol-v4/input-intent.ts:35-41 @82a618d4 - and not the bare string today's
/// wire happens to send. A string-shaped fixture would stay green through the
/// producer change and let the wrong card ship with a passing suite.
void main() {
  StateSessionController build(List<Map<String, dynamic>> items,
      {bool autoDrain = true}) {
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rest: {
          'queue': {'autoDrain': autoDrain},
        },
        queueItems: items,
      ),
    ));
    return c;
  }

  const plain1 = {'queueItemId': 'q1', 'text': 'first', 'order': {'admissionSeq': 0}};
  const guide = {
    'queueItemId': 'q2',
    'text': 'steer the running turn',
    'order': {'admissionSeq': 1},
    'delivery': {'requested': 'auto', 'admitted': 'guide'},
  };
  const plain2 = {'queueItemId': 'q3', 'text': 'third', 'order': {'admissionSeq': 2}};

  test('a guide is not drawn, counted or ordered as queued input', () {
    final c = build(const [plain1, guide, plain2]);
    final st = c.state.value;
    final ids = [for (final r in st.rows) r.id];
    expect(ids, containsAll(<String>['queue:q1', 'queue:q3']));
    expect(ids, isNot(contains('queue:q2')),
        reason: 'a pending guide must not render as a queued next-turn card');
    expect(st.queued, 2, reason: 'the guide is not waiting its turn');
    c.dispose();
  });

  test('a guide alone does not raise the paused banner', () {
    final c = build(const [guide], autoDrain: false);
    final st = c.state.value;
    expect(st.queued, 0);
    expect(st.queuePaused, isFalse,
        reason: 'nothing is queued, so there is nothing for the banner to '
            'explain');
    expect([for (final r in st.rows) r.id], isNot(contains('queue:q2')));
    c.dispose();
  });

  test('the bare string form is not the contract and is not treated as a guide',
      () {
    // Today's wire sends `delivery` as a bare string. Accepting both shapes
    // would make a producer that has not caught up look correct, so the string
    // form keeps the item in the queue - the old behaviour - until the object
    // arrives.
    const stringShaped = {
      'queueItemId': 'q4',
      'text': 'string-shaped',
      'delivery': 'guide',
    };
    final c = build(const [stringShaped]);
    final st = c.state.value;
    expect(st.queued, 1);
    expect([for (final r in st.rows) r.id], contains('queue:q4'));
    c.dispose();
  });
}
