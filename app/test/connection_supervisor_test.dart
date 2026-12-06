import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/connection_supervisor.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  const fast = [Duration(milliseconds: 1)];
  test('a first connect that fails is retried and shows the banner', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var connects = 0;
    final s = ConnectionSupervisor(
        states: c.stream, connect: () async => connects++, isReady: () => false, delays: fast);
    // No `ready` first: the very first connect fails. The client leaves
    // reconnecting to its subscribers (reev_ws_client.dart), so if the
    // supervisor declines here, nothing retries and the home screen's "could
    // not load workspaces" has no owner working on it.
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(connects, greaterThanOrEqualTo(1), reason: 'the first failure must be retried');
    expect(s.lost.value, isFalse, reason: 'the retry connected, so the banner is down again');
    expect(s.everReady.value, isFalse, reason: 'no ready state arrived, so the strip still says connecting');
    s.dispose();
  });

  test('the strip says "connecting" before the first ready, "lost" after it',
      () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async => throw StateError('down'),
        isReady: () => false,
        delays: fast);
    // Before any ready the hub is still connecting: the strip reuses the
    // splash's own connecting label rather than claiming a connection was lost.
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 5));
    expect(s.lost.value, isTrue);
    expect(s.everReady.value, isFalse, reason: 'nothing was ever connected');
    // One ready, and from then on a loss is a loss.
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(const Duration(milliseconds: 5));
    expect(s.lost.value, isFalse);
    expect(s.everReady.value, isTrue);
    s.dispose();
  });

  test('a first connect that keeps failing shows the banner and restarts once', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var tries = 0, restarts = 0;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async {
          tries++;
          throw StateError('down');
        },
        isReady: () => false,
        restart: () async => restarts++,
        delays: fast,
        restartAfter: 3);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 5));
    expect(s.lost.value, isTrue, reason: 'a hub that never answered is down to the user too');
    await Future<void>.delayed(const Duration(milliseconds: 80));
    expect(tries, 3);
    expect(restarts, 1, reason: 'the same policy a later failure gets');
    s.dispose();
  });

  test('after ready then drop: retries until connected, banner on then off', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var tries = 0;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async {
          if (++tries < 3) throw StateError('down');
        },
        isReady: () => false,
        restart: () async => fail('must not restart before 3 failures'),
        delays: const [Duration(milliseconds: 20)],
        restartAfter: 3);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 5));
    expect(s.lost.value, isTrue);
    await Future<void>.delayed(const Duration(milliseconds: 150));
    expect(tries, 3);
    expect(s.lost.value, isFalse);
    s.dispose();
  });

  test('restarts the runtime once after repeated failures', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var restarts = 0, tries = 0;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async {
          tries++;
          throw StateError('down');
        },
        isReady: () => false,
        restart: () async => restarts++,
        delays: fast,
        restartAfter: 3);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 80));
    expect(restarts, 1);
    expect(tries, 3);
    s.dispose();
  });

  test('failed connect attempts (disconnected events) do not stack loops', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var tries = 0;
    late ConnectionSupervisor s;
    s = ConnectionSupervisor(
        states: c.stream,
        connect: () async {
          tries++;
          c.add(ReevConnectionState.disconnected);
          if (tries < 2) throw StateError('x');
        },
        isReady: () => false,
        delays: fast);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 50));
    expect(tries, 2);
    s.dispose();
  });
  _stopTests();
}

// --- hub death vs "the user stopped it" -------------------------------------
//
// Two states the app could not tell apart: a hub the user stopped from the
// notification, and a hub that died. A stop used to look like a failure - the
// lost strip, four seconds of retries, then a silent restart, so Stop appeared
// to do nothing - and a restart attempted from the background spent the single
// attempt and left the app unable to recover at all.
void _stopTests() {
  const fast = [Duration(milliseconds: 1)];

  test('a hub the user stopped is not retried, restarted, or shown as lost',
      () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var connects = 0, restarts = 0;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async => connects++,
        isReady: () => false,
        restart: () async => restarts++,
        stoppedByUser: () async => true,
        delays: fast,
        restartAfter: 3);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 30));
    expect(connects, 0, reason: 'a stopped hub must not be reconnected to');
    expect(restarts, 0, reason: 'and must not be restarted behind his back');
    expect(s.lost.value, isFalse, reason: 'Stop is not a connection failure');
    expect(s.stopped.value, isTrue);
    s.dispose();
  });

  test('a stop landing mid-retry ends the loop and the attempt is re-armed',
      () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var restarts = 0;
    var stopped = false;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async {
          stopped = true; // the user taps Stop while we are retrying
          throw StateError('down');
        },
        isReady: () => false,
        restart: () async => restarts++,
        stoppedByUser: () async => stopped,
        delays: fast,
        restartAfter: 3);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 40));
    expect(restarts, 0);
    expect(s.stopped.value, isTrue);
    s.dispose();
  });

  test('resume re-arms the one restart attempt spent in the background',
      () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var restarts = 0;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async => throw StateError('down'),
        isReady: () => false,
        restart: () async => restarts++,
        delays: fast,
        restartAfter: 2);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 40));
    expect(restarts, 1, reason: 'one attempt, as before');

    // A second death before resume still cannot restart: the attempt is spent.
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 40));
    expect(restarts, 1);

    // Coming back to the foreground re-arms it, so the app can recover at all.
    s.onResume();
    await Future<void>.delayed(const Duration(milliseconds: 40));
    expect(restarts, 2, reason: 'resume must re-arm the attempt');
    s.dispose();
  });

  test('startExplicitly clears the stopped state and reconnects', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var connects = 0, starts = 0;
    var stopped = true;
    final s = ConnectionSupervisor(
        states: c.stream,
        connect: () async {
          connects++;
          stopped = false;
        },
        isReady: () => false,
        start: () async {
          starts++;
          stopped = false;
        },
        stoppedByUser: () async => stopped,
        delays: fast);
    c.add(ReevConnectionState.ready);
    await Future<void>.delayed(Duration.zero);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(s.stopped.value, isTrue);

    await s.startExplicitly();
    await Future<void>.delayed(const Duration(milliseconds: 30));
    expect(starts, 1);
    expect(s.stopped.value, isFalse);
    expect(connects, greaterThanOrEqualTo(1));
    s.dispose();
  });

}
