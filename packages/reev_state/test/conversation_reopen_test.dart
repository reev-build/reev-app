// Does a chat survive its screen?
//
// The phone's report is that leaving a chat while the agent runs kills it. The
// hub does not cancel a run when the last subscriber detaches - unsubscribe and
// drop_connection are bookkeeping, and ingest applies deltas before it looks at
// subscribers - so the question this test separates is the client's: does a
// screen that comes back ask for the session again, and does the answer carry
// what the run produced while nobody was listening?
import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

import 'fakes.dart';

void main() {
  test('a reopened chat asks for the session again and shows what the run produced',
      () async {
    final t = FakeTransport();
    final c = FakeClock();

    // First mount.
    final first = <ConversationState>[];
    final a = ConversationRepository(
        sessionId: 's1', transport: t, clock: c, onState: first.add);
    await a.connect();
    c.flushFrames();
    expect(t.subscribeCalls, 1);
    expect(first.last.status, ConversationStatus.live);

    // The screen goes away. The per-session provider disposes, the repository
    // closes, and the only thing that leaves the client is an unsubscribe.
    await a.close();
    expect(t.unsubscribed, isNotEmpty,
        reason: 'the topic subscription is released, and nothing else is sent');
    expect(t.subscribeCalls, 1,
        reason: 'closing the screen must not re-subscribe or restart anything');

    // The run keeps going in the hub while nothing is subscribed.
    final second = <ConversationState>[];
    final b = ConversationRepository(
        sessionId: 's1', transport: t, clock: c, onState: second.add);
    await b.connect();
    c.flushFrames();
    expect(t.subscribeCalls, 2, reason: 'the returning screen subscribes again');
    expect(t.forceSnapshotCalls.last, isFalse,
        reason: 'a fresh repository has no watermark, so it asks for a snapshot');

    // The hub answers a fresh subscribe with a snapshot, rows included.
    t.onFrame!(
        'sub2',
        ConversationFrame.snapshot(
            snap(9, [userRow(1), asstRow(2, 'the run finished')]),
            toSeq: 9,
            delivery: 'initial'));
    c.flushFrames();

    final rows = second.last.snapshot?.rows.window ?? const <Row>[];
    expect(rows.any((r) => r['text'] == 'the run finished'), isTrue,
        reason: 'the output produced while the screen was gone is there');
    expect(second.last.status, ConversationStatus.live);

    await b.close();
  });
}
