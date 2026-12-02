/// Hub-backed [SessionsIndexTransport]: subscribes to the
/// `sessions-index/<workspaceId>` topic over the v4/controller protocol
/// (same frame conventions as WorkspacesFeed: plain frames under
/// `v4/controller/frame`, nested {ack} subscribe results; gap recovery is
/// owned by SessionsIndexNotifier via reconnect).
library;

import 'dart:async';

import '../ws/reev_ws_client.dart';
import 'sessions_index.dart';

class WsSessionsIndexTransport implements SessionsIndexTransport {
  WsSessionsIndexTransport(this.client) {
    _ev = client.events.listen(_onEvent);
  }

  final ReevWsClient client;
  static const frameEvent = 'v4/controller/frame';

  late final StreamSubscription<ReevEvent> _ev;
  final Map<String, void Function(SessionsIndexFrame)> _handlers = {};
  final Map<String, String> _topics = {};
  final Map<String, List<Map<String, dynamic>>> _early = {};

  void _onEvent(ReevEvent e) {
    if (e.name != frameEvent) return;
    final f = (e.payload as Map).cast<String, dynamic>();
    final id = f['subscriptionId'];
    if (id is! String) return;
    final topic = _topics[id];
    if (topic != null && f['topic'] != topic) return;
    final h = _handlers[id];
    if (h == null) {
      (_early[id] ??= []).add(f); // a frame can beat the subscribe result
      return;
    }
    _deliver(f, h);
  }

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
        await client.request('v4/controller/subscribe', {'topic': topic});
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
    await client.request(
        'v4/controller/unsubscribe', {'subscriptionId': subscriptionId});
  }

  Future<void> dispose() => _ev.cancel();
}
