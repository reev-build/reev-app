import 'dart:async';
import 'dart:convert';

import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

class _Ch implements WsChannel {
  _Ch(this.onSend);
  final void Function(_Ch, Map<String, dynamic>) onSend;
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
  test('sendCommand opens the socket itself instead of failing with "not connected"', () async {
    final seen = <String>[];
    var connects = 0;
    final client = ReevWsClient(
        ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
        connector: (u, h) async {
          connects++;
          return _Ch((ch, m) {
            seen.add(m['method'] as String);
            if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': _hello()});
            if (m['method'] == 'v4/initialize') {
              ch.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
            }
            if (m['method'] == 'v4/command') ch.push({'id': m['id'], 'result': {'status': 'admitted'}});
          });
        });
    final t = ReevWsConversationTransport(client);
    expect(client.isReady, isFalse);
    try {
      await t.sendCommand(type: 'sendText', sessionId: 's1', payload: {'text': 'hi'});
    } catch (_) {
      // ack shape is not what this test is about
    }
    expect(connects, 1);
    expect(seen.take(2), ['v4/hello', 'v4/initialize']);
    expect(seen, contains('v4/command'));
    await client.dispose();
  });

  test('a connect failure surfaces as a connect error (nothing was sent)', () async {
    final client = ReevWsClient(
        ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
        connector: (u, h) async => throw StateError('refused'));
    final t = ReevWsConversationTransport(client);
    await expectLater(
        t.sendCommand(type: 'sendText', sessionId: 's1', payload: {'text': 'hi'}),
        throwsA(isA<TransportError>()
            .having((e) => e.message, 'message', contains('connect failed'))));
    await client.dispose();
  });
}
