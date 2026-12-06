/// Hub-backed [SessionsIndexTransport]: subscribes to the
/// `sessions-index/<workspaceId>` topic over the conversation wire
/// (`v4/conversation/subscribe`, frames as `v4/conversation/frame` carrying
/// {topic, subscriptionId, fromSeq, toSeq, payload}; gap recovery is owned by
/// SessionsIndexNotifier via reconnect).
///
/// The hub has no `v4/controller/*` methods at all, so there is nothing to try
/// first: an earlier version probed `v4/controller/subscribe` and only fell
/// back to this wire when the hub answered with the literal
/// `fault.method.unknown`. That made every app start spend a guaranteed-failing
/// RPC, and it hung the whole index on one exact error string.
library;

import 'dart:async';

import '../ws/reev_ws_client.dart';
import '../ws/wire_assembler.dart';
import 'sessions_index.dart';

class WsSessionsIndexTransport implements SessionsIndexTransport {
  WsSessionsIndexTransport(this.client) {
    _wireEv = client.events.listen(_onWireEvent);
  }

  late final StreamSubscription<ReevEvent> _wireEv;
  WireAssembler _assembler = WireAssembler(_isIndexFrame);
  int _assemblerSerial = -1;

  static bool _isIndexFrame(Map<String, dynamic> f) =>
      f['topic'] is String &&
      (f['topic'] as String).startsWith('sessions-index/') &&
      f['subscriptionId'] is String &&
      f['fromSeq'] is int &&
      f['toSeq'] is int &&
      f['payload'] is Map;

  void _onWireEvent(ReevEvent e) {
    if (e.name != frameEvent) return;
    final p = e.payload;
    if (p is! Map ||
        p['topic'] is! String ||
        !(p['topic'] as String).startsWith('sessions-index/')) {
      return; // conversation frames belong to the conversation transport
    }
    if (client.connectionSerial != _assemblerSerial) {
      _assembler = WireAssembler(_isIndexFrame);
      _assemblerSerial = client.connectionSerial;
    }
    for (final ev in _assembler.accept(p, DateTime.now().millisecondsSinceEpoch,
        wireBytes: utf8JsonLength(p))) {
      if (ev is! AssemblyComplete) continue;
      final f = ev.frame;
      final id = f['subscriptionId'] as String;
      final topic = _topics[id];
      if (topic != null && f['topic'] != topic) continue;
      final h = _handlers[id];
      if (h == null) {
        (_early[id] ??= []).add(f);
        continue;
      }
      _deliver(f, h);
    }
  }

  final ReevWsClient client;
  static const frameEvent = 'v4/conversation/frame';

  final Map<String, void Function(SessionsIndexFrame)> _handlers = {};
  final Map<String, String> _topics = {};
  final Map<String, List<Map<String, dynamic>>> _early = {};

  void _deliver(
      Map<String, dynamic> f, void Function(SessionsIndexFrame) onFrame) {
    final payload = (f['payload'] as Map).cast<String, dynamic>();
    final from = f['fromSeq'] as int;
    final to = f['toSeq'] as int;
    if (payload['kind'] == 'snapshot') {
      onFrame(SessionsIndexFrame.snapshot(
          (payload['snapshot'] as Map).cast<String, dynamic>(),
          toSeq: to));
      return;
    }
    onFrame(SessionsIndexFrame.deltas(
        (payload['deltas'] as List).cast<Map<String, dynamic>>(),
        fromSeq: from,
        toSeq: to));
  }

  @override
  Future<String> subscribe(String workspaceId,
      {required void Function(SessionsIndexFrame) onFrame}) async {
    await client.ensureConnected();
    final topic = 'sessions-index/$workspaceId';
    final res =
        await client.request('v4/conversation/subscribe', {'topic': topic});
    final ack = ((res as Map)['ack'] ?? res) as Map;
    final id = ack['subscriptionId'] as String;
    _handlers[id] = onFrame;
    _topics[id] = topic;
    for (final f in _early.remove(id) ?? const <Map<String, dynamic>>[]) {
      _deliver(f, onFrame);
    }
    return id;
  }

  @override
  Future<void> unsubscribe(String subscriptionId) async {
    _handlers.remove(subscriptionId);
    _topics.remove(subscriptionId);
    _early.remove(subscriptionId);
    await client.request('v4/conversation/unsubscribe',
        {'subscriptionId': subscriptionId});
  }

  Future<void> dispose() async {
    await _wireEv.cancel();
  }
}
