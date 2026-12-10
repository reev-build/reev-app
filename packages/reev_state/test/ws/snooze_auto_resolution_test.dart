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

/// A transport that answers `v4/command` with [ack] and records what was sent.
Future<(ReevInteractionCommands, List<Map<String, dynamic>>)> _commands(
    Map<String, dynamic> ack) async {
  final sent = <Map<String, dynamic>>[];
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
        final p = (m['params'] as Map).cast<String, dynamic>();
        sent.add(p);
        c.push({'id': m['id'], 'result': {'commandId': p['commandId'], 'revisionAtDecision': 0, ...ack}});
      }
    }),
  );
  await client.ensureConnected();
  return (ReevInteractionCommands(ReevWsConversationTransport(client)), sent);
}

PendingInteraction _ask({String id = 'ask-1'}) => PendingInteraction.tryParse({
      'interactionId': id, 'kind': 'userInput', 'createdAt': 1,
      'payload': {'kind': 'userInput', 'toolName': 'AskUserQuestion'},
    })!;

void main() {
  test('the tap sends snoozeInteractionAutoResolution with the interaction id', () async {
    final (cmds, sent) = await _commands({
      'status': 'accepted',
      'result': {'snoozed': true, 'state': 'snoozed'},
    });
    final outcome = await cmds.snoozeAutoResolution('s', _ask());
    expect(sent.single['type'], 'snoozeInteractionAutoResolution');
    expect(sent.single['payload'], {'interactionId': 'ask-1'});
    expect(sent.single.containsKey('baseRevision'), isFalse, reason: 'not a CAS command');
    expect(outcome.snoozed, isTrue);
    expect(outcome.refused, isFalse);
    expect(outcome.state, 'snoozed');
  });

  test('a refusal is not a snooze, and it still carries the state to draw', () async {
    final (cmds, _) = await _commands({
      'status': 'refused',
      'reasonCode': 'fault.session.interactionNotSnoozable',
      'message': 'nothing to snooze',
      'result': {'snoozed': false, 'state': 'visibleCountdown'},
    });
    final outcome = await cmds.snoozeInteractionAutoResolution('s', 'ask-1');
    expect(outcome.snoozed, isFalse);
    expect(outcome.refused, isTrue);
    expect(outcome.notSnoozable, isTrue);
    expect(outcome.state, 'visibleCountdown');
  });

  test('an accepted ack that says snoozed false is still a refusal', () async {
    final (cmds, _) = await _commands({'status': 'accepted', 'result': {}});
    final outcome = await cmds.snoozeInteractionAutoResolution('s', 'ask-1');
    expect(outcome.snoozed, isFalse);
    expect(outcome.refused, isTrue);
    expect(outcome.state, isNull);
  });

  test('a permission prompt has no countdown, so the tap is not offered', () async {
    final (cmds, sent) = await _commands({'status': 'accepted', 'result': {'snoozed': true}});
    final permission = PendingInteraction.tryParse({
      'interactionId': 'p1', 'kind': 'permission', 'createdAt': 1,
      'payload': {'kind': 'permission', 'toolName': 'Bash', 'options': []},
    })!;
    expect(() => cmds.snoozeAutoResolution('s', permission), throwsArgumentError);
    expect(sent, isEmpty);
  });
}
