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
  test('sendText maps delivery to payload.requestedDelivery; omits the key when unset', () async {
    // The last link of mid-turn steering: the composer passes Delivery, the
    // ws port forwards its name, and this mapping puts it on the wire. The
    // e2e that would cover it needs the Rust server binary, which dart-gates
    // skips, so the mapping is pinned here against a fake channel.
    final commands = <Map<String, dynamic>>[];
    final client = ReevWsClient(
        ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
        connector: (u, h) async => _Ch((ch, m) {
              if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': _hello()});
              if (m['method'] == 'v4/initialize') {
                ch.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
              }
              if (m['method'] == 'v4/command') {
                final env = (m['params'] as Map).cast<String, dynamic>();
                commands.add(env);
                ch.push({'id': m['id'], 'result': {
                  'commandId': env['commandId'], 'status': 'accepted', 'revisionAtDecision': 1,
                }});
              }
            }));
    final cmds = ReevComposerCommands(ReevWsConversationTransport(client),
        attachments: (id) => throw StateError('no uploads in this test'));
    try {
      await cmds.sendText(commandId: 'c-guide', sessionId: 's1', text: 'steer', delivery: 'guide');
      await cmds.sendText(commandId: 'c-plain', sessionId: 's1', text: 'plain');
    } finally {
      await client.dispose();
    }
    expect(commands, hasLength(2));
    final guided = (commands[0]['payload'] as Map).cast<String, dynamic>();
    expect(guided['requestedDelivery'], 'guide');
    final plain = (commands[1]['payload'] as Map).cast<String, dynamic>();
    expect(plain.containsKey('requestedDelivery'), isFalse);
  });

  test('the submission mode and plan flag ride sendText and createSession.firstInput', () async {
    // The host pins payload.mode / payload.planEnabled on the session before it
    // runs the input (engine_executor.rs:181-197) and reads firstInput.mode /
    // firstInput.planEnabled for a new session (:626-640). The client sent
    // neither, so a mode picked on a draft died in the composer.
    final commands = <Map<String, dynamic>>[];
    final client = ReevWsClient(
        ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
        connector: (u, h) async => _Ch((ch, m) {
              if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': _hello()});
              if (m['method'] == 'v4/initialize') {
                ch.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
              }
              if (m['method'] == 'v4/command') {
                final env = (m['params'] as Map).cast<String, dynamic>();
                commands.add(env);
                ch.push({'id': m['id'], 'result': {
                  'commandId': env['commandId'], 'status': 'accepted', 'revisionAtDecision': 1,
                  'sessionId': 's-new',
                }});
              }
            }));
    final cmds = ReevComposerCommands(ReevWsConversationTransport(client),
        attachments: (id) => throw StateError('no uploads in this test'));
    try {
      await cmds.sendText(
          commandId: 'c-mode', sessionId: 's1', text: 'go', mode: 'build', planEnabled: true);
      await cmds.sendText(commandId: 'c-none', sessionId: 's1', text: 'plain');
      await cmds.sendText(
          commandId: 'c-new', sessionId: null, workspaceId: '/w', text: 'first',
          mode: 'build', planEnabled: true);
    } finally {
      await client.dispose();
    }
    final sent = (commands[0]['payload'] as Map).cast<String, dynamic>();
    expect(sent['mode'], 'build');
    expect(sent['planEnabled'], isTrue);
    final bare = (commands[1]['payload'] as Map).cast<String, dynamic>();
    expect(bare.containsKey('mode'), isFalse,
        reason: 'a draft with no pick sends no mode at all');
    expect(bare.containsKey('planEnabled'), isFalse);
    final first = ((commands[2]['payload'] as Map)['firstInput'] as Map).cast<String, dynamic>();
    expect(first['mode'], 'build');
    expect(first['planEnabled'], isTrue);
  });

  test('the accelerated execution rides sendText and createSession.firstInput', () async {
    // Rows 28/29: the composer forwards the card's execution beside the
    // selection on the request, and both payload branches have to carry it -
    // a draft's first send builds firstInput, every later one builds payload -
    // or an accelerated turn silently runs unaccelerated on one of them.
    final commands = <Map<String, dynamic>>[];
    final client = ReevWsClient(
        ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
        connector: (u, h) async => _Ch((ch, m) {
              if (m['method'] == 'v4/hello') ch.push({'id': m['id'], 'result': _hello()});
              if (m['method'] == 'v4/initialize') {
                ch.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
              }
              if (m['method'] == 'v4/command') {
                final env = (m['params'] as Map).cast<String, dynamic>();
                commands.add(env);
                ch.push({'id': m['id'], 'result': {
                  'commandId': env['commandId'], 'status': 'accepted', 'revisionAtDecision': 1,
                  'sessionId': 's-new',
                }});
              }
            }));
    final cmds = ReevComposerCommands(ReevWsConversationTransport(client),
        attachments: (id) => throw StateError('no uploads in this test'));
    const selection = {
      'providerId': 'account:zai-highspeed-card',
      'modelId': 'glm-x',
    };
    const execution = {
      'selectionScope': 'execution',
      'requestAuth': {'scheme': 'card', 'token': 't0k'},
      'selectionFallback': {'mode': 'session'},
    };
    try {
      await cmds.sendText(
          commandId: 'c-acc', sessionId: 's1', text: 'go',
          modelSelection: selection, modelExecution: execution);
      await cmds.sendText(commandId: 'c-none', sessionId: 's1', text: 'plain');
      await cmds.sendText(
          commandId: 'c-new', sessionId: null, workspaceId: '/w', text: 'first',
          modelSelection: selection, modelExecution: execution);
    } finally {
      await client.dispose();
    }
    final sent = (commands[0]['payload'] as Map).cast<String, dynamic>();
    expect(sent['modelExecution'], execution);
    expect(sent['modelSelection'], selection);
    final bare = (commands[1]['payload'] as Map).cast<String, dynamic>();
    expect(bare.containsKey('modelExecution'), isFalse,
        reason: 'an ordinary send carries no execution at all');
    final first = ((commands[2]['payload'] as Map)['firstInput'] as Map).cast<String, dynamic>();
    expect(first['modelExecution'], execution);
    expect(first['modelSelection'], selection);
  });
}
