import 'dart:async';
import 'dart:convert';

import 'package:reev_state/reev_state.dart';
import 'package:test/test.dart';

class _Channel implements WsChannel {
  _Channel(this.onSend);
  final void Function(_Channel, Map<String, dynamic>) onSend;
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
  test('resolvePermission sends the content key only when content is given', () async {
    final answers = <Map<String, dynamic>>[];
    final client = ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, h) async => _Channel((c, m) {
        if (m['method'] == 'v4/hello') {
          c.push({'id': m['id'], 'result': {
            'kind': 'hello', 'protocolVersion': 3, 'connectionId': 'c1',
            'clientMode': 'web-remote-replayable', 'deliveryProfile': 'replayable', 'serverTime': 1,
            'capabilities': {'nativeDialogs': false, 'localTerminal': false, 'binaryFrames': false, 'compression': 'none'},
            'auth': {},
          }});
        }
        if (m['method'] == 'v4/initialize') {
          c.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
        }
        if (m['method'] == 'v4/command') {
          final p = m['params'] as Map;
          answers.add(((p['payload'] as Map)['answer'] as Map).cast<String, dynamic>());
          c.push({'id': m['id'], 'result': {'commandId': p['commandId'], 'status': 'accepted', 'revisionAtDecision': 0}});
        }
      }),
    );
    await client.ensureConnected();
    final cmds = ReevInteractionCommands(ReevWsConversationTransport(client));
    final i = PendingInteraction.tryParse({
      'interactionId': 'p1', 'kind': 'permission', 'createdAt': 1,
      'payload': {'kind': 'permission', 'toolName': 'CreateWorkflow', 'options': [
        {'optionId': 'a1', 'label': 'Allow', 'kind': 'allowOnce'},
      ]},
    })!;
    await cmds.resolvePermission('s', i, 'a1');
    await cmds.resolvePermission('s', i, 'a1', content: {'subagent_model': null, 'max_concurrency': 4});
    expect(answers[0], {'optionId': 'a1'});
    expect(answers[1], {'optionId': 'a1', 'content': {'subagent_model': null, 'max_concurrency': 4}});
  });
}
