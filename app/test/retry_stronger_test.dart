import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/retry_stronger.dart';

void main() {
  test('accepted: calls retryStronger then marks the retried turn', () async {
    final calls = <String>[];
    final params = <Map<String, dynamic>>[];
    // The mark goes out on the positional transport (provider.routeOutcome is an
    // FnChannel, services_backend.rs:10-21), so it is its own fake and its own list.
    final marks = <List<Object?>>[];
    final r = await retryStronger((m, p) async {
      calls.add(m);
      params.add(p);
      return m == retryStrongerMethod ? {'turnId': 't2', 'tier': 2} : null;
    }, sessionId: 's1', retriedTurnId: 't1', markRpc: (m, args) async {
      calls.add(m);
      marks.add(args);
      return null;
    });
    await Future<void>.delayed(Duration.zero);
    expect(r.status, RetryStrongerStatus.accepted);
    expect(r.turnId, 't2');
    expect(calls, [retryStrongerMethod, routeOutcomeMarkMethod]);
    expect(params.single, {'sessionId': 's1'});
    expect(marks.single, [
      {'turnId': 't1', 'event': 'retry_stronger'}
    ]);
  });
  test('alreadyTopTier is reported and nothing is marked', () async {
    final calls = <String>[];
    final r = await retryStronger((m, p) async {
      calls.add(m);
      throw Exception('alreadyTopTier');
    }, sessionId: 's1', retriedTurnId: 't1');
    expect(r.status, RetryStrongerStatus.alreadyTopTier);
    expect(calls, [retryStrongerMethod]);
  });
  test('other failure and no rpc', () async {
    expect(
        (await retryStronger((m, p) async => throw Exception('boom'),
                sessionId: 's'))
            .status,
        RetryStrongerStatus.failed);
    expect((await retryStronger(null, sessionId: 's')).status,
        RetryStrongerStatus.unavailable);
  });
  test('a failing mark never breaks the retry', () async {
    final r = await retryStronger((m, p) async {
      if (m == routeOutcomeMarkMethod) throw Exception('off');
      return {'turnId': 't2'};
    }, sessionId: 's', retriedTurnId: 't1');
    await Future<void>.delayed(Duration.zero);
    expect(r.status, RetryStrongerStatus.accepted);
  });
  test('nextTier gates the button', () async {
    expect(await nextTierAvailable((m, p) async => {'alreadyTopTier': false}, 's'), isTrue);
    expect(await nextTierAvailable((m, p) async => {'alreadyTopTier': true}, 's'), isFalse);
    expect(await nextTierAvailable((m, p) async => throw Exception('x'), 's'), isFalse);
    expect(await nextTierAvailable(null, 's'), isFalse);
  });
}
