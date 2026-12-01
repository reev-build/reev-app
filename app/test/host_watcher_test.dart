import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_watcher.dart';
import 'package:reev_state/reev_state.dart' as rs;

import 'host_services_test.dart' show FakeRpc;

void main() {
  test('watch subscribes, routes push events by id, unwatch on dispose', () async {
    final events = StreamController<rs.ReevEvent>.broadcast();
    addTearDown(events.close);
    final rpc = FakeRpc({
      'host/file-watcher/watch': {'id': 'w1'},
    });
    final w = await HostFileWatcher.watch(rpc.fn, path: '/w', events: events.stream);
    expect(rpc.calls[0].$1, 'host/_subscribe');
    expect(rpc.calls[0].$2, {
      'channels': ['file-watcher'],
    });
    expect(rpc.calls[1].$2, {'path': '/w'});

    final got = <HostFsEvent>[];
    final sub = w.events.listen(got.add);
    events.add(const rs.ReevEvent('host/event', {
      'channel': 'file-watcher',
      'event': 'events',
      'data': {
        'id': 'w1',
        'events': [
          {'type': 'add', 'path': '/w/new.dart'},
          {'type': 'change', 'path': '/w/a.dart'},
        ],
      },
    }));
    // Other watch ids and channels are ignored.
    events.add(const rs.ReevEvent('host/event', {
      'channel': 'file-watcher',
      'event': 'events',
      'data': {
        'id': 'w2',
        'events': [
          {'type': 'unlink', 'path': '/w/x'},
        ],
      },
    }));
    events.add(const rs.ReevEvent('host/event', {
      'channel': 'terminal',
      'event': 'data',
      'data': {'id': 'w1', 'data': 'x'},
    }));
    await pumpEventQueue();
    expect(got.map((e) => '${e.type}:${e.path}'), ['add:/w/new.dart', 'change:/w/a.dart']);

    await w.dispose();
    expect(rpc.calls[2].$1, 'host/file-watcher/unwatch');
    expect(rpc.calls[3].$1, 'host/_unsubscribe');
    await sub.cancel();
  });

  test('poll fallback drains events when no push stream exists', () async {
    var polls = 0;
    Future<Object?> rpc(String method, Map<String, dynamic> params) async {
      if (method == 'host/file-watcher/watch') return {'id': 'w9'};
      if (method == 'host/file-watcher/poll') {
        polls++;
        return {
          'events': polls == 1
              ? [
                  {'type': 'unlinkDir', 'path': '/w/build'},
                ]
              : [],
        };
      }
      return null;
    }

    final w = await HostFileWatcher.watch(rpc,
        path: '/w', pollInterval: const Duration(milliseconds: 10));
    final got = <HostFsEvent>[];
    final sub = w.events.listen(got.add);
    await Future<void>.delayed(const Duration(milliseconds: 50));
    expect(got.single.type, 'unlinkDir');
    expect(got.single.path, '/w/build');
    await sub.cancel();
    await w.dispose();
    final n = polls;
    await Future<void>.delayed(const Duration(milliseconds: 30));
    expect(polls, n); // polling stopped after dispose
  });
}
