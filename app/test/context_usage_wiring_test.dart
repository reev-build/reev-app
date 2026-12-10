// The composer's context ring reads TaskRuntime.usage, and nothing ever
// pushed the snapshot's usage into it, so the ring was a dead decoration.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart' as pane;
import 'package:reev_state/reev_state.dart';

StateSessionController controller({void Function(int, int)? onUsage}) =>
    StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      usageFn: onUsage,
    );

ConversationState withUsage(Object? usage) => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rest: {'usage': usage},
      ),
    );

void main() {
  test('usage.contextWindow drives the ring', () {
    final calls = <List<int>>[];
    final c = controller(onUsage: (u, s) => calls.add([u, s]));
    c.update(withUsage({
      'contextWindow': {'usedTokens': 12345, 'maxTokens': 200000}
    }));
    expect(calls, [
      [12345, 200000]
    ]);
    c.dispose();
  });

  test('no context window leaves the ring alone, a zero size keeps the used count', () {
    final calls = <List<int>>[];
    final c = controller(onUsage: (u, s) => calls.add([u, s]));
    c.update(withUsage(null));
    c.update(withUsage({'contextWindow': null}));
    // maxTokens 0 is "the host could not resolve the window", not "nothing is used": the count is real
    // and the popup shows it, so it is not dropped with the window.
    c.update(withUsage({
      'contextWindow': {'usedTokens': 10, 'maxTokens': 0}
    }));
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(seq: 1),
    ));
    expect(calls, [
      [10, 0]
    ]);
    c.dispose();
  });

  test('the usage label is pushed with the number it describes', () {
    final labels = <String?>[];
    final calls = <List<int>>[];
    final c = StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
      usageFn: (u, s) => calls.add([u, s]),
      usageSourceFn: labels.add,
    );
    // A compaction rewrites the count as an estimate and says so; the provider's
    // own usage event says provider; a host that sends no label sends null,
    // which the composer reads as an estimate rather than as a provider count.
    c.update(withUsage({
      'contextWindow': {'usedTokens': 10, 'maxTokens': 100, 'source': 'estimate'}
    }));
    c.update(withUsage({
      'contextWindow': {'usedTokens': 20, 'maxTokens': 100, 'source': 'provider'}
    }));
    c.update(withUsage({
      'contextWindow': {'usedTokens': 30, 'maxTokens': 100}
    }));
    expect(labels, ['estimate', 'provider', null]);
    expect(calls, [
      [10, 100],
      [20, 100],
      [30, 100]
    ]);
    c.dispose();
  });

  test('a controller without a usage sink still updates', () {
    final c = controller();
    c.update(withUsage({
      'contextWindow': {'usedTokens': 1, 'maxTokens': 2}
    }));
    expect(c.state.value.rows, isEmpty);
    c.dispose();
  });

  test('the pane state is unaffected by usage', () {
    final c = controller();
    c.update(withUsage({
      'contextWindow': {'usedTokens': 5, 'maxTokens': 10}
    }));
    expect(c.state.value, isA<pane.SessionPaneState>());
    c.dispose();
  });
}
