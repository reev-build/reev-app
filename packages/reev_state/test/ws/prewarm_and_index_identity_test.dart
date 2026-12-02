import 'dart:async';
import 'dart:convert';

import 'package:riverpod/riverpod.dart';
import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

class FakeChannel implements WsChannel {
  FakeChannel(this.onSend);
  final void Function(FakeChannel, Map<String, dynamic>) onSend;
  final _ctl = StreamController<String>();
  @override
  Stream<String> get messages => _ctl.stream;
  @override
  void send(String text) => onSend(this, jsonDecode(text) as Map<String, dynamic>);
  void push(Object m) => _ctl.add(jsonEncode(m));
  @override
  Future<void> close() async => _ctl.close();
}

Map<String, dynamic> _hello() => {
      'kind': 'hello', 'protocolVersion': 3, 'connectionId': 'c1',
      'clientMode': 'web-remote-replayable', 'deliveryProfile': 'replayable', 'serverTime': 1,
      'capabilities': {'nativeDialogs': false, 'localTerminal': false, 'binaryFrames': false, 'compression': 'none'},
      'auth': {},
    };

void main() {
  test('prewarmSession adopts the ACK result sessionId when the hub assigns one', () async {
    // ignore: unused_local_variable
    late FakeChannel ch;
    final client = ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, h) async => ch = FakeChannel((c, m) {
        if (m['method'] == 'v4/hello') c.push({'id': m['id'], 'result': _hello()});
        if (m['method'] == 'v4/initialize') {
          c.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
        }
        if (m['method'] == 'v4/command') {
          c.push({'id': m['id'], 'result': {
            'commandId': (m['params'] as Map)['commandId'], 'status': 'accepted',
            'revisionAtDecision': 0, 'result': {'sessionId': 'hub-assigned-1'},
          }});
        }
      }),
    );
    await client.ensureConnected();
    final cmds = ReevComposerCommands(ReevWsConversationTransport(client),
        attachments: (id) => throw UnimplementedError());
    final sid = await cmds.prewarmSession(workspaceId: 'ws1');
    expect(sid, 'hub-assigned-1');
  });

  test('prewarmSession keeps the client-picked id when the ACK carries none', () async {
    // ignore: unused_local_variable
    late FakeChannel ch;
    final client = ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, h) async => ch = FakeChannel((c, m) {
        if (m['method'] == 'v4/hello') c.push({'id': m['id'], 'result': _hello()});
        if (m['method'] == 'v4/initialize') {
          c.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
        }
        if (m['method'] == 'v4/command') {
          c.push({'id': m['id'], 'result': {
            'commandId': (m['params'] as Map)['commandId'], 'status': 'accepted',
            'revisionAtDecision': 0,
          }});
        }
      }),
    );
    await client.ensureConnected();
    final cmds = ReevComposerCommands(ReevWsConversationTransport(client),
        attachments: (id) => throw UnimplementedError());
    final sid = await cmds.prewarmSession(workspaceId: 'ws1', sessionId: 'draft-9');
    expect(sid, 'draft-9');
  });

  test('sessions-index subscribes with the workspace identity, not the path', () async {
    final seen = <String>[];
    final c = ProviderContainer(overrides: [
      sessionsIndexTransportProvider.overrideWithValue(_FakeIndexTransport(seen)),
    ]);
    addTearDown(c.dispose);
    c.listen(sessionsIndexProvider(const WorkspaceKey('/w', identity: 'acme:/w')), (p, n) {});
    c.listen(sessionsIndexProvider(const WorkspaceKey('/plain')), (a, b) {});
    await Future<void>.delayed(Duration.zero);
    await Future<void>.delayed(Duration.zero);
    expect(seen, containsAll(<String>['acme:/w', '/plain']));
  });
}

class _FakeIndexTransport implements SessionsIndexTransport {
  _FakeIndexTransport(this.seen);
  final List<String> seen;
  @override
  Future<String> subscribe(String workspaceId,
      {required void Function(SessionsIndexFrame) onFrame}) async {
    seen.add(workspaceId);
    return 'sub-${seen.length}';
  }

  @override
  Future<void> unsubscribe(String subscriptionId) async {}
}
