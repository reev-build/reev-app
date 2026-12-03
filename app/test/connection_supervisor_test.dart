import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/connection_supervisor.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  const fast = [Duration(milliseconds: 1)];
  test('does nothing before the first ready (bootstrap owns first load)', () async {
    final c = StreamController<ReevConnectionState>.broadcast();
    var connects = 0;
    final s = ConnectionSupervisor(
        states: c.stream, connect: () async => connects++, isReady: () => false, delays: fast);
    c.add(ReevConnectionState.disconnected);
    await Future<void>.delayed(const Duration(milliseconds: 20));
    expect(connects, 0);
    expect(s.lost.value, isFalse);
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
}
