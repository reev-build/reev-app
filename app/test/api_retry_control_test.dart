// The retry line never drew. The bridge publishes control.apiRetry before the
// sleep and clears it on the next attempt's first content (v4_bridge.rs:421-436),
// and the controller reads canStop and lastError out of that same control object
// (:985, :415) while dropping this key, so the renderer's field stayed null for
// the whole life of the app.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

ConversationState stateWith(Object? apiRetry) => ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: const [
          {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
          {'rowId': 2, 'kind': 'userInput', 'text': 'fix it', 'turnId': 't1'},
        ], totalCount: 2),
        rest: {
          'control': {'canStop': true, 'apiRetry': apiRetry},
        },
      ),
    );

Map<String, Object?> retry({int attempt = 3, int? maxAttempts = 5, int? status}) =>
    {
      'turnId': 't1',
      'delayMs': 4000,
      'nextAttempt': attempt,
      if (maxAttempts != null) 'maxAttempts': maxAttempts,
      'reason': 'rate limited',
      if (status != null) 'statusCode': status,
    };

void main() {
  test('a control patch carrying apiRetry reaches the pane state', () {
    final c = controller();
    c.update(stateWith(retry()));
    final r = c.state.value.apiRetry;
    expect(r, isNotNull, reason: 'nothing parsed control.apiRetry before this');
    expect(r!.attempt, 3);
    expect(r.maxRetries, 4, reason: 'the wire budget is attempts, the line counts retries');
    c.dispose();
  });

  test('the provider status travels with the notice', () {
    final c = controller();
    c.update(stateWith(retry(status: 429)));
    expect(c.state.value.apiRetry!.statusCode, 429);
    c.dispose();
  });

  test('the first two attempts draw nothing', () {
    for (final a in [1, 2]) {
      final c = controller();
      c.update(stateWith(retry(attempt: a)));
      expect(c.state.value.apiRetry, isNull, reason: 'attempt $a is ordinary loading');
      c.dispose();
    }
  });

  test('a missing budget draws nothing rather than inventing a denominator', () {
    final c = controller();
    c.update(stateWith(retry(maxAttempts: null)));
    expect(c.state.value.apiRetry, isNull);
    c.dispose();
  });

  test('the notice clears when the engine clears it', () {
    final c = controller();
    c.update(stateWith(retry()));
    expect(c.state.value.apiRetry, isNotNull);
    // The next attempt's first content: the bridge republishes control with
    // apiRetry null, and the line must go with it.
    c.update(stateWith(null));
    expect(c.state.value.apiRetry, isNull);
    c.dispose();
  });

  test('a control patch is replaced wholesale, as the wire replaces keys', () {
    // state.updated replaces a key rather than deep-merging it (apply.dart:52),
    // and the bridge always builds the whole control object, so a patch that
    // carries no apiRetry is a control object with no notice in it.
    final c = controller();
    c.update(stateWith(retry()));
    expect(c.state.value.apiRetry, isNotNull);
    c.update(ConversationState(
      status: ConversationStatus.live,
      snapshot: ConversationSnapshot(
        seq: 2,
        rows: RowsWindow(window: const [
          {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
        ], totalCount: 1),
        rest: const {
          'control': {'canStop': true},
        },
      ),
    ));
    expect(c.state.value.apiRetry, isNull);
    c.dispose();
  });
}
