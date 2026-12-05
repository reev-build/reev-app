import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/gen_ui_host.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

/// Pins RpcGenUiHost's outgoing payloads against the hub gen-ui channel
/// contract (rpc-fixtures gen-ui/*.json: "params": [ {...} ]): every method
/// sends an argument array. readDocument/getState put the flat target at
/// argument 0; setState puts {target, state} there. A bare object as params
/// fails the channel with proto.invalidPayload.
void main() {
  const target = GenUiStateTarget(
    workspacePath: '/ws/demo',
    sessionId: 's1',
    path: '/ws/demo/.zcode/gen-ui/counter.html',
  );

  late List<(String, Map<String, dynamic>)> calls;
  late RpcGenUiHost host;

  setUp(() {
    calls = [];
    host = RpcGenUiHost(
      rpc: (method, params) async {
        calls.add((method, params));
        if (method == 'host/gen-ui/readDocument') {
          return {'path': target.path, 'html': '<html></html>'};
        }
        return null;
      },
      events: const Stream.empty(),
      workspacePath: target.workspacePath,
      sessionId: target.sessionId,
      canSend: () => true,
      online: () => true,
      sendUserMessage: (_, _) async {},
    );
  });

  test('readDocument sends the flat target as argument 0', () async {
    final doc = await host.readDocument(target);
    expect(doc.path, target.path);
    expect(calls, hasLength(1));
    final (method, params) = calls.single;
    expect(method, 'host/gen-ui/readDocument');
    final args = (params['args'] as List).cast<Map>();
    expect(args, hasLength(1));
    expect(args.single.keys, containsAll(['workspacePath', 'sessionId', 'path']));
    expect(args.single.containsKey('target'), isFalse);
    expect(args.single['path'], target.path);
  });

  test('getState sends the flat target as argument 0, matching the fixture', () async {
    await host.getState(target);
    final (method, params) = calls.single;
    expect(method, 'host/gen-ui/getState');
    final args = (params['args'] as List).cast<Map>();
    expect(args, hasLength(1));
    expect(args.single.keys, containsAll(['workspacePath', 'sessionId', 'path']));
    expect(args.single.containsKey('target'), isFalse);
  });

  test('setState sends {target, state} as argument 0 and echoes locally', () async {
    const state = GenUiWidgetState(modelContent: {'count': 1});
    final events = host.onStateChanged(target).first;
    await host.setState(target, state);
    final (method, params) = calls.single;
    expect(method, 'host/gen-ui/setState');
    final args = (params['args'] as List).cast<Map>();
    expect(args, hasLength(1));
    final inner = (args.single['target'] as Map).cast<String, Object?>();
    expect(inner.keys, containsAll(['workspacePath', 'sessionId', 'path']));
    expect(args.single['state'], {
      'modelContent': {'count': 1},
      'privateContent': null,
    });
    // Local echo: listeners see the new state without a hub round-trip.
    final echoed = await events;
    expect(echoed?.modelContent, {'count': 1});
  });

  test('onStateChanged filters remote events to the target', () async {
    final ctl = StreamController<({String name, Object? payload})>();
    final h = RpcGenUiHost(
      rpc: (m, p) async => null,
      events: ctl.stream,
      workspacePath: target.workspacePath,
      sessionId: target.sessionId,
      canSend: () => true,
      online: () => true,
      sendUserMessage: (_, _) async {},
    );
    final seen = <GenUiWidgetState?>[];
    final sub = h.onStateChanged(target).listen(seen.add);
    ctl.add((name: 'gen-ui.onStateChanged', payload: {
      'target': {
        'workspacePath': target.workspacePath,
        'sessionId': target.sessionId,
        'path': target.path,
      },
      'state': {'modelContent': 7, 'privateContent': null},
    }));
    // Other target: filtered out.
    ctl.add((name: 'gen-ui.onStateChanged', payload: {
      'target': {
        'workspacePath': target.workspacePath,
        'sessionId': target.sessionId,
        'path': '/ws/demo/.zcode/gen-ui/other.html',
      },
      'state': {'modelContent': 9, 'privateContent': null},
    }));
    // Other event name: filtered out.
    ctl.add((name: 'session.updated', payload: const {}));
    await Future<void>.delayed(Duration.zero);
    expect(seen, hasLength(1));
    expect(seen.single?.modelContent, 7);
    await sub.cancel();
    await ctl.close();
  });
}
