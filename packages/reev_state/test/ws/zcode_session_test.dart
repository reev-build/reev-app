import 'dart:async';
import 'dart:convert';

import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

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

void main() {
  group('ZcodeSessionApi (overlay6/7 contract)', () {
    late List<Map<String, dynamic>> sent;
    late FakeChannel channel;
    late ReevWsClient client;
    late ZcodeSessionApi api;

    setUp(() async {
      sent = [];
      client = ReevWsClient(
        ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
        connector: (u, hdr) async {
          channel = FakeChannel((ch, m) {
            sent.add(m);
            switch (m['method']) {
              case 'v4/hello':
                ch.push({'id': m['id'], 'result': {
                  'kind': 'hello', 'protocolVersion': 3, 'connectionId': 'c1',
                  'clientMode': 'web-remote-replayable', 'deliveryProfile': 'replayable',
                  'serverTime': 1,
                  'capabilities': {'nativeDialogs': false, 'localTerminal': false,
                      'binaryFrames': false, 'compression': 'none'},
                  'auth': {},
                }});
              case 'v4/initialize':
                ch.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
              default:
                ch.push({'id': m['id'], 'result': {'ok': true}});
            }
          });
          return channel;
        },
      );
      await client.ensureConnected();
      api = ZcodeSessionApi(client);
      sent.clear();
    });

    tearDown(() async => client.dispose());

    test('sendMessage issues host/zcode-session/sendMessage with {sessionId, content}', () async {
      await api.sendMessage(sessionId: 's1', content: 'ship it');
      expect(sent.single['method'], 'host/zcode-session/sendMessage');
      expect(sent.single['params'], {'sessionId': 's1', 'content': 'ship it'});
    });

    test('control commands map to their CLI-forwarded methods', () async {
      await api.stopSession('s1');
      await api.compactSession('s1');
      await api.forkSession('s1');
      await api.setPlanEnabled(sessionId: 's1', enabled: true);
      await api.setMode(sessionId: 's1', mode: 'plan');
      expect(sent.map((m) => m['method']), [
        'host/zcode-session/stopSession',
        'host/zcode-session/compactSession',
        'host/zcode-session/forkSession',
        'host/zcode-session/setPlanEnabled',
        'host/zcode-session/setMode',
      ]);
      expect(sent[3]['params'], {'sessionId': 's1', 'enabled': true});
      expect(sent[4]['params'], {'sessionId': 's1', 'mode': 'plan'});
    });

    test('resolveInteraction answers a host request', () async {
      await api.resolveInteraction(requestId: 'r9', answer: {'optionId': 'allow'});
      expect(sent.single['method'], 'host/zcode-session/resolveInteraction');
      expect(sent.single['params'], {'requestId': 'r9', 'answer': {'optionId': 'allow'}});
    });

    test('live streaming envelope arrives as ZcodeSessionEvent (model.streaming)', () async {
      final got = <ZcodePush>[];
      final sub = api.pushes.listen(got.add);
      channel.push({
        'event': 'zcode-session/event',
        'payload': {
          'sessionId': 's1',
          'event': {
            'type': 'session.event',
            'event': {
              'eventId': 'e1', 'seq': 3, 'sessionId': 's1', 'timestamp': 1,
              'type': 'model.streaming',
              'payload': {'assistantMessageId': 'm7', 'delta': 'abc', 'done': false, 'kind': 'text_delta'},
            },
          },
        },
      });
      await Future<void>.delayed(Duration.zero);
      final e = got.single as ZcodeSessionEvent;
      expect(e.sessionId, 's1');
      expect(e.type, 'model.streaming');
      expect(e.payload['delta'], 'abc');
      expect(e.payload['done'], false);
      await sub.cancel();
    });

    test('permission + userInput requests are typed and carry requestId', () async {
      final got = <ZcodePush>[];
      final sub = api.pushes.listen(got.add);
      channel.push({
        'event': 'zcode-session/event',
        'payload': {'sessionId': 's1', 'event': {'type': 'permission.request',
            'request': {'requestId': 'r1', 'options': []}}},
      });
      channel.push({
        'event': 'zcode-session/event',
        'payload': {'sessionId': 's1', 'event': {'type': 'userInput.request',
            'request': {'requestId': 'r2', 'questions': []}}},
      });
      await Future<void>.delayed(Duration.zero);
      expect(got, hasLength(2));
      expect((got[0] as ZcodePermissionRequest).requestId, 'r1');
      expect((got[1] as ZcodeUserInputRequest).requestId, 'r2');
      await sub.cancel();
    });

    test('state.updated and unknown event types', () async {
      final got = <ZcodePush>[];
      final sub = api.pushes.listen(got.add);
      channel.push({'event': 'zcode-session/event', 'payload': {'sessionId': 's1',
          'event': {'type': 'state.updated', 'notification': {'phase': 'idle'}}}});
      channel.push({'event': 'zcode-session/event', 'payload': {'sessionId': 's1',
          'event': {'type': 'mystery.future'}}});
      channel.push({'event': 'v4/conversation/frame', 'payload': {}});
      await Future<void>.delayed(Duration.zero);
      expect(got, hasLength(1));
      expect((got.single as ZcodeStateUpdated).notification['phase'], 'idle');
      await sub.cancel();
    });
  });
}
