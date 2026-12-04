import 'dart:async';
import 'dart:convert';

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

Map<String, dynamic> goodHello() => {
      'kind': 'hello', 'protocolVersion': 3, 'connectionId': 'c1',
      'clientMode': 'web-remote-replayable', 'deliveryProfile': 'replayable', 'serverTime': 1,
      'capabilities': {'nativeDialogs': false, 'localTerminal': false, 'binaryFrames': false, 'compression': 'none'},
      'auth': {},
    };

/// One `v4/conversation/frame` notification. The hub wraps the logical frame in
/// a wire envelope (wire v3): the assembler rejects anything without
/// wireVersion/kind/logicalFrameId/logicalFrameOrdinal/deliveryKind, and the
/// logical frame must carry the same topic and subscriptionId.
Map<String, dynamic> convFrame({
  required String topic,
  required String subscriptionId,
  required int ordinal,
  required int fromSeq,
  required int toSeq,
  required Map<String, dynamic> payload,
  String deliveryKind = 'initial',
}) =>
    {
      'event': 'v4/conversation/frame',
      'payload': {
        'wireVersion': 3,
        'kind': 'complete',
        'deliveryKind': deliveryKind,
        'logicalFrameId': 'lf-$ordinal',
        'logicalFrameOrdinal': ordinal,
        'topic': topic,
        'subscriptionId': subscriptionId,
        'frame': {
          'topic': topic,
          'subscriptionId': subscriptionId,
          'fromSeq': fromSeq,
          'toSeq': toSeq,
          'payload': payload,
        },
      },
    };

void main() {
  test('subscribe streams snapshot+deltas over the conversation wire; frame before ack is buffered; unsubscribe posts',
      () async {
    late FakeChannel ch;
    final methods = <String>[];
    final client = ReevWsClient(
      ReevWsConfig(uri: Uri.parse('ws://x/ws'), token: 't', clientId: 'cid'),
      connector: (u, h) async => ch = FakeChannel((c, m) {
        methods.add('${m['method']}');
        if (m['method'] == 'v4/hello') c.push({'id': m['id'], 'result': goodHello()});
        if (m['method'] == 'v4/initialize') {
          c.push({'id': m['id'], 'result': {'ok': true, 'clientId': 'cid', 'protocolVersion': 3}});
        }
        if (m['method'] == 'v4/conversation/subscribe') {
          expect((m['params'] as Map)['topic'], 'sessions-index//ws1');
          // frame arrives BEFORE the subscribe result: must be buffered
          c.push(convFrame(
            topic: 'sessions-index//ws1',
            subscriptionId: 'sub-7',
            ordinal: 1,
            fromSeq: 0,
            toSeq: 1,
            payload: {'kind': 'snapshot', 'snapshot': {
              'workspaceId': '/ws1', 'logEpoch': 'e1',
              'sessions': [{'sessionId': 's1', 'title': 'T'}],
            }},
          ));
          c.push({'id': m['id'], 'result': {'ack': {'subscriptionId': 'sub-7'}}});
        }
        if (m['method'] == 'v4/conversation/unsubscribe') {
          c.push({'id': m['id'], 'result': null});
        }
      }),
    );
    final t = WsSessionsIndexTransport(client);
    final frames = <SessionsIndexFrame>[];
    final id = await t.subscribe('/ws1', onFrame: frames.add);
    expect(id, 'sub-7');
    await Future<void>.delayed(Duration.zero);
    expect(frames, hasLength(1));
    expect(frames.single.snapshot!['workspaceId'], '/ws1');
    expect(frames.single.toSeq, 1);

    ch.push(convFrame(
      topic: 'sessions-index//ws1',
      subscriptionId: 'sub-7',
      ordinal: 2,
      fromSeq: 1,
      toSeq: 2,
      deliveryKind: 'online',
      payload: {'kind': 'deltas', 'deltas': [
        {'op': 'session.upserted', 'session': {'sessionId': 's2', 'title': 'U'}},
      ]},
    ));
    await Future<void>.delayed(Duration.zero);
    expect(frames, hasLength(2));
    expect(frames[1].fromSeq, 1);
    expect(frames[1].deltas!.single['op'], 'session.upserted');

    // foreign topic ignored
    ch.push(convFrame(
      topic: 'conversation/other',
      subscriptionId: 'sub-7',
      ordinal: 3,
      fromSeq: 2,
      toSeq: 3,
      deliveryKind: 'online',
      payload: {'kind': 'deltas', 'deltas': []},
    ));
    await Future<void>.delayed(Duration.zero);
    expect(frames, hasLength(2));

    await t.unsubscribe('sub-7');
    // The hub has no v4/controller/* methods. Nothing may be sent there: the
    // index used to open with a subscribe that could only ever fail, and the
    // fallback hung on the exact string 'fault.method.unknown'.
    expect(methods.where((m) => m.startsWith('v4/controller/')), isEmpty,
        reason: 'the sessions index must not call v4/controller/*');
    expect(methods, contains('v4/conversation/subscribe'));
    expect(methods, contains('v4/conversation/unsubscribe'));
    await client.dispose();
  });
}
