// Rebuild safety for ConversationController: a Notifier instance persists
// across rebuilds, so a watched-provider swap (reconnect replacing the
// transport through ProviderScope updateOverrides) re-runs build() on the
// same instance. The old repository must be closed (onDispose fires before
// the next build assigns) and the second assignment must not throw.
import 'package:reev_state/reev_state.dart';
import 'package:riverpod/riverpod.dart';
import 'package:test/test.dart';

import 'fakes.dart';

void main() {
  test('transport swap rebuilds without LateInitializationError, closes old repo',
      () async {
    final t1 = FakeTransport();
    final t2 = FakeTransport();
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(t1),
    ]);
    addTearDown(c.dispose);

    final states = <ConversationState>[];
    final sub = c.listen(conversationProvider('s1'), (_, s) => states.add(s));
    addTearDown(sub.close);
    // Let build #1, its connect microtask and the subscribe ack settle.
    await pumpEventQueue();
    expect(t1.subscribeCalls, 1);

    // Same container, new transport instance: this is what a reconnect does.
    c.updateOverrides([conversationTransportProvider.overrideWithValue(t2)]);
    await pumpEventQueue();

    // build() ran again on the same notifier: no LateInitializationError, and
    // the state is the fresh repository's (live after the ack), not the
    // closed one's.
    final s = c.read(conversationProvider('s1'));
    expect(s.status, ConversationStatus.live);
    // The old repository was closed before the new one was assigned: it
    // released its subscription on the old transport.
    expect(t1.unsubscribed, ['sub1']);
    // The new repository subscribed on the new transport.
    expect(t2.subscribeCalls, 1);
  });
}
