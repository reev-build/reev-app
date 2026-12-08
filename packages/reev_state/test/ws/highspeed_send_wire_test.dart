import 'dart:async';
import 'dart:convert';

import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

/// The Dart half of the send port: an accelerated turn is expressed as `modelSelection`
/// plus an optional `modelExecution` on the send (the reference's
/// `zcodeSessionSendParamsSchema`). The engine tests prove the engine honours the bag;
/// these prove the client actually puts it on the wire, because a composer wired to a
/// call that silently drops it would stay green everywhere else.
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
  late List<Map<String, dynamic>> sent;
  late ReevWsClient client;
  late ZcodeSessionApi api;

  setUp(() async {
    sent = [];
    client = ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, hdr) async {
        final channel = FakeChannel((ch, m) {
          sent.add(m);
          switch (m['method']) {
            case 'v4/hello':
              ch.push({
                'id': m['id'],
                'result': {
                  'kind': 'hello',
                  'protocolVersion': 3,
                  'connectionId': 'c1',
                  'clientMode': 'web-remote-replayable',
                  'deliveryProfile': 'replayable',
                  'serverTime': 1,
                  'capabilities': {
                    'nativeDialogs': false,
                    'localTerminal': false,
                    'binaryFrames': false,
                    'compression': 'none'
                  },
                  'auth': {},
                }
              });
            case 'v4/initialize':
              ch.push({
                'id': m['id'],
                'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}
              });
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

  test('a send carrying the card puts the selection and the execution on the wire',
      () async {
    await api.sendMessage(
      sessionId: 's1',
      content: 'ship it',
      modelSelection: {
        'providerId': 'account:zai-highspeed-card',
        'modelId': 'glm-x',
        'options': {'reasoningLevel': 'high'},
      },
      modelExecution: {
        'selectionScope': 'execution',
        'requestAuth': {
          'apiKey': 'sk-card',
          'headers': {'X-Highspeed-Card-ID': 'c1'},
        },
        'selectionFallback': {
          'providerId': 'account:zai-highspeed-card',
          'rules': [
            {'reason': 'highspeed_card_expired', 'providerErrorCode': '3402'}
          ],
          'target': {'providerId': 'orig', 'modelId': 'm0'},
        },
      },
    );

    expect(sent.single['method'], 'host/zcode-session/sendMessage');
    final p = sent.single['params'] as Map<String, dynamic>;
    expect(p['sessionId'], 's1');
    expect(p['content'], 'ship it');
    expect((p['modelSelection'] as Map)['providerId'],
        'account:zai-highspeed-card');
    final me = p['modelExecution'] as Map;
    expect(me['selectionScope'], 'execution');
    expect((me['requestAuth'] as Map)['headers']['X-Highspeed-Card-ID'], 'c1');
    expect((me['selectionFallback'] as Map)['rules'], isNotEmpty);
  });

  test('a plain send is exactly what it was: sessionId and content', () async {
    await api.sendMessage(sessionId: 's1', content: 'ship it');

    expect(sent.single['params'], {'sessionId': 's1', 'content': 'ship it'});
  });

  test('an execution without a selection is refused before it is sent', () async {
    await expectLater(
      api.sendMessage(
        sessionId: 's1',
        content: 'ship it',
        modelExecution: {'selectionScope': 'execution'},
      ),
      throwsA(isA<ArgumentError>()),
    );
    expect(sent, isEmpty, reason: 'nothing goes on the wire');
  });
}
