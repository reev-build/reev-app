import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_terminal.dart';
import 'package:reev_state/reev_state.dart' as rs;

import 'host_services_test.dart' show FakeRpc;

void main() {
  group('HostTerminal over push events', () {
    test('create/write/resize/dispose payloads; data and exit routed by id', () async {
      final events = StreamController<rs.ReevEvent>.broadcast();
      addTearDown(events.close);
      final rpc = FakeRpc({
        'host/terminal/create': {'id': '7', 'shell': '/bin/zsh', 'fontFamily': 'monospace'},
      });
      final t = await HostTerminal.create(rpc.fn,
          cols: 80, rows: 24, cwd: '/w', events: events.stream);
      expect(rpc.calls.first.$2, {'cols': 80, 'rows': 24, 'cwd': '/w'});
      expect(t.id, '7');
      expect(t.shell, '/bin/zsh');

      final got = <String>[];
      final sub = t.output.listen(got.add);
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'data',
        'data': {'id': '7', 'data': 'hello '},
      }));
      // A different terminal id and a different channel are ignored.
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'data',
        'data': {'id': '8', 'data': 'nope'},
      }));
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'file-watcher',
        'event': 'events',
        'data': {'id': '7', 'events': []},
      }));
      events.add(const rs.ReevEvent('v4/conversation/frame', {}));
      await pumpEventQueue();
      expect(got, ['hello ']);

      await t.write('ls\n');
      expect(rpc.calls[1].$1, 'host/terminal/write');
      expect(rpc.calls[1].$2, {'id': '7', 'data': 'ls\n'});
      await t.resize(120, 40);
      expect(rpc.calls[2].$2, {'id': '7', 'cols': 120, 'rows': 40});

      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'exit',
        'data': {'id': '7', 'exitCode': 3},
      }));
      expect(await t.exitCode, 3);
      await sub.cancel();
      expect(t.output, emitsDone);

      await t.dispose();
      expect(rpc.calls.last.$1, 'host/terminal/dispose');
      expect(rpc.calls.last.$2, {'id': '7'});
      await t.dispose(); // idempotent
      expect(rpc.calls.where((c) => c.$1 == 'host/terminal/dispose').length, 1);
    });
  });

  group('HostTerminal overlay-88 frames', () {
    test('data frames with an offset key are base64-decoded (utf8)', () async {
      final events = StreamController<rs.ReevEvent>.broadcast();
      addTearDown(events.close);
      final rpc = FakeRpc({
        'host/terminal/create': {'id': '9', 'shell': '/bin/bash', 'mode': 'pty'},
      });
      final t = await HostTerminal.create(rpc.fn,
          cols: 80, rows: 24, events: events.stream);
      expect(t.id, '9');

      final got = <String>[];
      final sub = t.output.listen(got.add);
      // 'echo hi\n' as base64, engine frame shape {id, offset, data}.
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'data',
        'data': {'id': '9', 'offset': 0, 'data': 'ZWNobyBoaQo='},
      }));
      // Multibyte utf8 survives the round trip: 'أهلا 👋\n'.
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'data',
        'data': {'id': '9', 'offset': 8, 'data': '2KPZh9mE2Kcg8J+Riwo='},
      }));
      // No offset key: raw string passes through unchanged.
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'data',
        'data': {'id': '9', 'data': 'raw '},
      }));
      await pumpEventQueue();
      expect(got, ['echo hi\n', 'أهلا 👋\n', 'raw ']);
      await sub.cancel();
      await t.dispose();
    });
  });

  group('HostTerminal read-poll fallback (no event stream)', () {
    test('polls read, emits data and finishes on exit', () async {
      var reads = 0;
      Future<Object?> rpc(String method, Map<String, dynamic> params) async {
        if (method == 'host/terminal/create') return {'id': '1', 'shell': '/bin/sh'};
        if (method == 'host/terminal/read') {
          reads++;
          return reads < 2
              ? {'data': 'chunk', 'exited': false, 'exitCode': null}
              : {'data': '', 'exited': true, 'exitCode': 0};
        }
        return null;
      }

      final t = await HostTerminal.create(rpc,
          cols: 80, rows: 24, pollInterval: const Duration(milliseconds: 10));
      final got = <String>[];
      final sub = t.output.listen(got.add);
      expect(await t.exitCode, 0);
      await pumpEventQueue();
      expect(got, ['chunk']);
      await sub.cancel();
      await t.dispose();
    });
  });

  group('HostTerminals channel subscription', () {
    test('one subscribe for many terminals, unsubscribe after the last', () async {
      final events = StreamController<rs.ReevEvent>.broadcast();
      addTearDown(events.close);
      var next = 0;
      final calls = <String>[];
      Future<Object?> rpc(String method, Map<String, dynamic> params) async {
        calls.add(method);
        if (method == 'host/terminal/create') return {'id': '${next++}', 'shell': '/bin/sh'};
        if (method == 'host/_subscribe') return {'channels': ['terminal']};
        return null;
      }

      final m = HostTerminals(rpc, events.stream);
      final a = await m.create(cols: 80, rows: 24);
      final b = await m.create(cols: 80, rows: 24);
      expect(calls.where((c) => c == 'host/_subscribe').length, 1);

      // First terminal exits: still subscribed for the second.
      events.add(const rs.ReevEvent('host/event', {
        'channel': 'terminal',
        'event': 'exit',
        'data': {'id': '0', 'exitCode': 0},
      }));
      expect(await a.exitCode, 0);
      await pumpEventQueue();
      expect(calls, isNot(contains('host/_unsubscribe')));

      await b.dispose();
      await pumpEventQueue();
      expect(calls, contains('host/_unsubscribe'));
      expect(calls.last, 'host/_unsubscribe');
    });
  });
}
