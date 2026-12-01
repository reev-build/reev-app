import 'dart:async';

import 'reev_ws_client.dart';

/// One workspace fact from the `controller/workspaces` topic.
class WorkspaceFact {
  const WorkspaceFact({
    required this.workspacePath,
    this.workspaceIdentity,
    this.sourceServerId,
    this.serverDisplayName,
    this.remoteSessionId,
    this.sourceAvailability = 'offline',
    this.connectionState = 'disconnected',
  });

  factory WorkspaceFact.fromJson(Map<String, dynamic> j) => WorkspaceFact(
        workspacePath: j['workspacePath'] as String,
        workspaceIdentity: j['workspaceIdentity'] as String?,
        sourceServerId: j['sourceServerId'] as String?,
        serverDisplayName: j['serverDisplayName'] as String?,
        remoteSessionId: j['remoteSessionId'] as String?,
        sourceAvailability: (j['sourceAvailability'] as String?) ?? 'offline',
        connectionState: (j['connectionState'] as String?) ?? 'disconnected',
      );

  final String workspacePath;
  final String? workspaceIdentity;
  final String? sourceServerId;
  final String? serverDisplayName;
  final String? remoteSessionId;
  final String sourceAvailability; // online | offline
  final String connectionState; // connecting|online|closing|failed|disconnected|reconnecting

  /// `workspaceIdentity.trim() || workspacePath`. This is the `workspaceId` for createSession
  /// and the `sessions-index/<workspaceId>` topic.
  String get workspaceKey {
    final i = workspaceIdentity?.trim();
    return (i == null || i.isEmpty) ? workspacePath : i;
  }

  /// Identity minus the trailing `:<path>` (e.g. `remote:ssh:dev`), or null for local workspaces.
  String? get authority {
    final i = workspaceIdentity?.trim();
    if (i == null || i.isEmpty) return null;
    final suffix = ':$workspacePath';
    if (i.endsWith(suffix) && i.length > suffix.length) return i.substring(0, i.length - suffix.length);
    return null;
  }

  /// ComposerScope `host`: the remote authority or `local`.
  String get host => authority ?? 'local';

  bool get isOnline => sourceAvailability == 'online';
}

/// Typed `controller/workspaces` subscription: snapshot replaces the list, deltas
/// (`workspace.upserted` / `workspace.removed`) patch it, a seq gap triggers a same-subscription
/// resync. On connection loss the feed goes dead and emits on [lost]; call [subscribe] again
/// (it resumes with the remembered epoch and seq).
///
/// ASSUMPTIONS (from the publisher report, not captured from a live hub): frames arrive as
/// plain (unfragmented) frames under event [frameEvent]; subscribe/resync results nest `{ack}`
/// like the conversation topic.
class WorkspacesFeed {
  WorkspacesFeed(this.client,
      {this.topic = 'controller/workspaces', this.frameEvent = 'v4/controller/frame'}) {
    _ev = client.events.listen(_onEvent);
    _lostSub = client.connectionLost.listen(_onLost);
  }

  final ReevWsClient client;
  final String topic;
  final String frameEvent;

  late final StreamSubscription<ReevEvent> _ev;
  late final StreamSubscription<String> _lostSub;
  final _changes = StreamController<List<WorkspaceFact>>.broadcast(sync: true);
  final _lost = StreamController<String>.broadcast(sync: true);
  final Map<String, WorkspaceFact> _byPath = {};
  final Map<String, List<Map<String, dynamic>>> _early = {};
  String? _subId;
  String? _epoch;
  int? _seq;
  bool _resyncing = false;
  bool hasSnapshot = false;

  List<WorkspaceFact> get workspaces => List.unmodifiable(_byPath.values);
  Stream<List<WorkspaceFact>> get changes => _changes.stream;
  Stream<String> get lost => _lost.stream;
  String? get subscriptionId => _subId;

  Future<void> subscribe() async {
    await client.ensureConnected();
    final params = <String, dynamic>{
      'topic': topic,
      if (_epoch != null && _seq != null) 'base': {'logEpoch': _epoch, 'seq': _seq},
    };
    final res = await client.request('v4/controller/subscribe', params) as Map;
    final ack = (res['ack'] ?? res) as Map;
    final id = ack['subscriptionId'] as String;
    _subId = id;
    for (final f in _early.remove(id) ?? const <Map<String, dynamic>>[]) {
      _apply(f);
    }
  }

  Future<void> unsubscribe() async {
    final id = _subId;
    _subId = null;
    if (id == null) return;
    await client.request('v4/controller/unsubscribe', {'subscriptionId': id});
  }

  Future<void> dispose() async {
    await _ev.cancel();
    await _lostSub.cancel();
    await _changes.close();
    await _lost.close();
  }

  void _onLost(String reason) {
    if (_subId == null) return;
    _subId = null;
    _resyncing = false;
    _early.clear();
    _lost.add(reason);
  }

  void _onEvent(ReevEvent e) {
    if (e.name != frameEvent) return;
    final f = (e.payload as Map).cast<String, dynamic>();
    if (f['topic'] != topic) return;
    final id = f['subscriptionId'];
    if (id is! String) return;
    if (_subId == null || id != _subId) {
      (_early[id] ??= []).add(f); // frame can beat the subscribe response
      return;
    }
    _apply(f);
  }

  void _apply(Map<String, dynamic> f) {
    final payload = (f['payload'] as Map).cast<String, dynamic>();
    final from = f['fromSeq'] as int, to = f['toSeq'] as int;
    if (payload['kind'] == 'snapshot') {
      final snap = (payload['snapshot'] as Map).cast<String, dynamic>();
      _byPath.clear();
      for (final w in (snap['workspaces'] as List? ?? const [])) {
        final fact = WorkspaceFact.fromJson((w as Map).cast<String, dynamic>());
        _byPath[fact.workspacePath] = fact;
      }
      _epoch = (snap['logEpoch'] as String?) ?? (f['logEpoch'] as String?);
      _seq = to;
      _resyncing = false;
      hasSnapshot = true;
      _changes.add(workspaces);
      return;
    }
    if (!hasSnapshot || _resyncing) return; // recovery snapshot will cover it
    if (to <= (_seq ?? 0)) return; // duplicate
    if (from != _seq) {
      unawaited(_resync());
      return;
    }
    for (final d in (payload['deltas'] as List).cast<Map<String, dynamic>>()) {
      switch (d['op']) {
        case 'workspace.upserted':
          final fact = WorkspaceFact.fromJson((d['workspace'] as Map).cast<String, dynamic>());
          _byPath[fact.workspacePath] = fact;
        case 'workspace.removed':
          _byPath.remove(d['workspacePath']);
      }
    }
    _seq = to;
    _changes.add(workspaces);
  }

  Future<void> _resync() async {
    final id = _subId;
    if (id == null || _resyncing) return;
    _resyncing = true;
    try {
      await client.request('v4/controller/resync', {
        'subscriptionId': id,
        'base': null, // gap recovery always asks for a fresh snapshot
      });
    } catch (_) {
      _resyncing = false;
      rethrow;
    }
  }
}
