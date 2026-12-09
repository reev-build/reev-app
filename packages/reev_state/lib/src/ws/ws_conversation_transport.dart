import 'dart:async';

import '../conversation/conversation_repository.dart';
import '../conversation/file_rewind.dart';
import '../conversation/models.dart';
import '../conversation/row_target.dart';
import '../conversation/transport.dart';
import '../core/errors.dart';
import '../core/scheduler.dart';
import 'reev_ws_client.dart';
import 'wire_assembler.dart';

const resyncFirstFrameDeadlineMs = 30000;

class _Sub {
  _Sub(this.id, this.sessionId, this.onFrame, this.serial);
  final String id;
  final String sessionId;
  final void Function(String, ConversationFrame) onFrame;
  final int serial; // connection this subscription lives on
  String? epoch;
  bool recoveryInFlight = false;
  Timer? recoveryDeadline;
  int invalidPayloadStrikes = 0;
  bool dead = false;
}

class CommandAckResult {
  CommandAckResult(this.commandId, this.status, this.revisionAtDecision,
      {this.reasonCode, this.message, this.result});
  final String commandId, status;
  final int revisionAtDecision;
  final String? reasonCode, message;
  final Object? result;

  /// `accepted` means admitted, not completed: effects arrive as topic frames.
  bool get isAdmitted => status == 'accepted' || status == 'duplicate';
  bool get needsRefresh => status == 'stale';
  factory CommandAckResult.fromJson(Map<String, dynamic> j) => CommandAckResult(
      j['commandId'] as String, j['status'] as String, (j['revisionAtDecision'] as num).toInt(),
      reasonCode: j['reasonCode'] as String?, message: j['message'] as String?, result: j['result']);
}

/// [ConversationTransport] over [ReevWsClient]: topic subscriptions, wire-frame assembly,
/// resume bases, same-subscription resync, rowsRange. Commands go through [sendCommand].
///
/// Reconnect is repository-driven: when the socket is lost every live subscription emits
/// `connectionLost`, the repository applies its 250/1000/3000/8000 backoff and calls
/// `subscribe` again; `subscribe` re-opens the socket (one attempt per call) and resumes from
/// the repository's `snapshot.seq` with the remembered `logEpoch`.
/// TS `COMMANDS_REQUIRING_BASE_REVISION` (15): envelope needs `baseRevision`.
const commandsRequiringBaseRevision = {
  'applyFileRewind', 'forkAssistant', 'editUserQuery', 'retryTurn', 'setAssistantFeedback',
  'sendQueuedNow', 'editQueueItem', 'reorderQueueItem', 'deleteQueueItem', 'setAutoDrain',
  'switchModelConfig', 'switchCollaborationMode', 'setFollowupMode', 'pauseGoal', 'resumeGoal',
};

/// TS `ROW_TARGETING` commands: envelope also needs `baseLogEpoch`.
const rowTargetingCommands = {
  'applyFileRewind', 'forkAssistant', 'editUserQuery', 'retryTurn', 'setAssistantFeedback',
  'setHighspeedMetrics',
};

/// Capability: a transport that can send command envelopes on a session.
///
/// [ConversationTransport] carries subscriptions only. Commands - and the CAS
/// `baseRevision` some of them need - are this capability, so a caller that has
/// to commit something checks for this interface instead of for the concrete WS
/// class, and any transport that can send commands works (the test fake does).
abstract class CommandTransport {
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
  });
}

class ReevWsConversationTransport
    implements ConversationTransport, SignalingTransport, CommandTransport {
  ReevWsConversationTransport(this.client, {this.clock = const SystemClock()}) {
    _evSub = client.events.listen(_onEvent);
    _lostSub = client.connectionLost.listen(_onLost);
  }

  final ReevWsClient client;
  final Clock clock;
  final Map<String, _Sub> _subs = {};
  final Map<String, String> _epochBySession = {};
  final _signals = StreamController<TransportSignal>.broadcast(sync: true);
  late final StreamSubscription<ReevEvent> _evSub;
  late final StreamSubscription<String> _lostSub;
  late WireAssembler _assembler = _newAssembler();
  int _assemblerSerial = -1;
  // frames that raced ahead of the subscribe ack
  final Map<String, List<AssemblyComplete>> _early = {};
  int commandsSent = 0;
  final List<String> diagnostics = [];

  WireAssembler _newAssembler() => WireAssembler(isValidConversationFrame);

  @override
  Stream<TransportSignal> get signals => _signals.stream;

  // ---- subscribe / recover / unsubscribe / rowsRange ----

  @override
  Future<SubscribeAck> subscribe(
    String sessionId, {
    int? sinceSeq,
    bool forceSnapshot = false,
    required void Function(String subscriptionId, ConversationFrame frame) onFrame,
  }) async {
    await client.ensureConnected();
    if (client.connectionSerial != _assemblerSerial) {
      _assembler = _newAssembler();
      _assemblerSerial = client.connectionSerial;
    }
    final epoch = _epochBySession[sessionId];
    final params = <String, dynamic>{
      'topic': 'conversation/$sessionId',
      // v4 subscribe has no forceSnapshot: no base means a snapshot
      if (!forceSnapshot && sinceSeq != null && epoch != null)
        'base': {'logEpoch': epoch, 'seq': sinceSeq},
    };
    final res = ((await _call('v4/conversation/subscribe', params)) as Map)['ack'] as Map;
    final id = res['subscriptionId'] as String;
    final sub = _Sub(id, sessionId, onFrame, client.connectionSerial)
      ..epoch = res['logEpoch'] as String?;
    _subs[id] = sub;
    if (sub.epoch != null) _epochBySession[sessionId] = sub.epoch!;
    for (final c in _early.remove(id) ?? const <AssemblyComplete>[]) {
      _deliver(sub, c);
    }
    return SubscribeAck(id, mode: (res['mode'] as String?) ?? 'snapshot');
  }

  @override
  Future<void> recover(String subscriptionId, {required int fromSeq}) async {
    final sub = _subs[subscriptionId];
    if (sub == null || sub.dead) throw _closedErr('unknown subscription $subscriptionId');
    if (sub.recoveryInFlight) return; // single flight
    await _resync(sub, fromSeq: fromSeq, force: false);
  }

  Future<void> _resync(_Sub sub, {int? fromSeq, required bool force}) async {
    sub.recoveryInFlight = true;
    sub.recoveryDeadline?.cancel();
    sub.recoveryDeadline = clock.after(const Duration(milliseconds: resyncFirstFrameDeadlineMs), () {
      if (sub.dead || !sub.recoveryInFlight) return;
      sub.recoveryInFlight = false;
      unawaited(_resync(sub, force: true).catchError((Object _) {}));
    });
    final epoch = _epochBySession[sub.sessionId];
    try {
      await _call('v4/conversation/resync', {
        'subscriptionId': sub.id,
        // `base` is a required key: null = no base
        'base': !force && fromSeq != null && epoch != null ? {'logEpoch': epoch, 'seq': fromSeq} : null,
      });
    } catch (e) {
      sub.recoveryInFlight = false;
      sub.recoveryDeadline?.cancel();
      rethrow;
    }
  }

  @override
  Future<void> unsubscribe(String subscriptionId) async {
    final sub = _subs.remove(subscriptionId);
    if (sub == null) return; // belonged to a dead connection: server already dropped it
    sub.dead = true;
    sub.recoveryDeadline?.cancel();
    _assembler.discard('conversation/${sub.sessionId}', sub.id);
    if (!client.isReady || sub.serial != client.connectionSerial) return;
    await _call('v4/conversation/unsubscribe',
        {'topic': 'conversation/${sub.sessionId}', 'subscriptionId': subscriptionId});
  }

  String? epochFor(String sessionId) => _epochBySession[sessionId];

  @override
  Future<List<Row>> rowsRange(String sessionId,
      {required int beforeRowId, required int limit}) async {
    final res = await _call('v4/conversation/rowsRange',
        {'sessionId': sessionId, 'beforeRowId': beforeRowId, 'limit': limit.clamp(1, 200)}) as Map;
    return (res['rows'] as List).cast<Row>();
  }

  /// The read-only rewind preview for one row's turn
  /// (`v4/conversation/fileRewindPreview`). Read-only by construction: the host
  /// reaches the rewinder's `preview`, which cannot restore anything
  /// (reev-hub/src/rewind.rs:150-181), so this call can never apply a rewind.
  ///
  /// The query is revision-guarded (reev-protocol/src/hub.rs:1802-1812), so the
  /// caller passes the revision it is looking at and this adds the session's own
  /// log epoch. A refusal is thrown as [FileRewindRefused] with the host's code
  /// kept verbatim, because the three refusals lead to different sentences.
  Future<Map<String, dynamic>> previewFileRewind(
    String sessionId, {
    required int rowId,
    required String entityId,
    required int baseRevision,
  }) async {
    final epoch = _epochBySession[sessionId];
    if (epoch == null || epoch.isEmpty) {
      // The hub refuses a query with no epoch as an invalid payload; saying so
      // here points at the real cause (nothing subscribed yet) instead of
      // blaming the payload.
      throw StateError('previewFileRewind needs the session log epoch: subscribe first');
    }
    try {
      final res = await _call('v4/conversation/fileRewindPreview', {
        'sessionId': sessionId,
        'target': rowTarget(rowId, entityId),
        'baseRevision': baseRevision,
        'baseLogEpoch': epoch,
      });
      return (res as Map).cast<String, dynamic>();
    } on TransportError catch (e) {
      throw FileRewindRefused(fileRewindRefusalFor(e.message), e.message);
    }
  }

  /// The apply half (`applyFileRewind`, row-targeted CAS). The preview above is
  /// what the user sees first; this runs only after they confirm.
  Future<CommandAckResult> applyFileRewind(
    String sessionId, {
    required int rowId,
    required String entityId,
    required int baseRevision,
  }) =>
      sendCommand(
        type: 'applyFileRewind',
        sessionId: sessionId,
        payload: {
          'target': rowTarget(rowId, entityId),
        },
        baseRevision: baseRevision,
      );

  // ---- commands (never replayed) ----

  /// Send one command envelope. A connection loss fails the call with
  /// `fault.websocket.connectionClosed`; the caller decides, the transport never resends.
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
    bool checkBase = true,
  }) async {
    // baseLogEpoch defaults to the epoch of the subscribed session
    if (sessionId != null) baseLogEpoch ??= _epochBySession[sessionId];
    if (checkBase) {
      if (commandsRequiringBaseRevision.contains(type) && baseRevision == null) {
        throw ArgumentError('$type requires baseRevision (CAS command)');
      }
      if (rowTargetingCommands.contains(type) && (baseLogEpoch == null || baseLogEpoch.trim().isEmpty)) {
        throw ArgumentError('$type requires baseLogEpoch (row-targeting command)');
      }
    }
    // Commands never reconnect by themselves (ReevWsClient.request fails with
    // "not connected"), and nothing else opens the socket before the first
    // subscription: a first send, or a send after the socket died with no
    // subscriber to re-open it, failed forever. Opening the socket is not a
    // replay (nothing has been sent yet); a connect failure is thrown as-is.
    await client.ensureConnected();
    commandsSent++;
    final env = {
      'commandId': commandId ?? newCommandId(),
      'clientId': client.config.clientId,
      'sessionId': sessionId,
      if (baseRevision != null) 'baseRevision': baseRevision,
      if (baseLogEpoch != null) 'baseLogEpoch': baseLogEpoch,
      'type': type,
      'payload': payload,
      'issuedAt': clock.nowMs(),
    };
    final res = await _call('v4/command', env) as Map; // params ARE the envelope
    return CommandAckResult.fromJson(res.cast<String, dynamic>());
  }

  /// `resolveInteraction` (answer a pending permission/elicitation). Not a CAS command. The
  /// payload schema is not in the Rust crate: pass the TS payload verbatim; the ACK is returned.
  Future<CommandAckResult> resolveInteraction(String sessionId, Map<String, dynamic> payload, {String? commandId}) =>
      sendCommand(type: 'resolveInteraction', sessionId: sessionId, payload: payload, commandId: commandId);

  /// Wire a command into a repository: optimistic overlay, ack handling, and the 2 s
  /// accepted-input watchdog (which recovers by resync, never by replaying the command).
  Future<CommandAckResult> sendTracked(
    ConversationRepository repo, {
    required String type,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
  }) async {
    final id = commandId ?? newCommandId();
    repo.markCommandPending(OptimisticCommand(id, type, clock.nowMs()));
    try {
      final ack = await sendCommand(
          type: type,
          sessionId: repo.sessionId,
          payload: payload,
          commandId: id,
          baseRevision: baseRevision,
          baseLogEpoch: baseLogEpoch);
      if (ack.isAdmitted) {
        final r = ack.result;
        repo.expectAcceptedInputProjection(id,
            inputId: r is Map && r['inputId'] is String ? r['inputId'] as String : null);
      } else {
        repo.settleCommand(id); // rejected/stale/failed: the optimistic row goes away
      }
      return ack;
    } catch (_) {
      repo.settleCommand(id);
      rethrow;
    }
  }

  // ---- internals ----

  TransportError _closedErr(String m) =>
      TransportError(TransportErrorKind.runtimeRecycled, 'fault.websocket.connectionClosed: $m');

  /// Raw request on the ready socket with server errors mapped to [TransportError].
  Future<Object?> call(String method, Map<String, dynamic> params) => _call(method, params);

  /// [call] for argument-array handlers (the `usage` channel); same error mapping.
  Future<Object?> callArgs(String method, List<Object?> args) async {
    try {
      return await client.requestArgs(method, args);
    } on ReevRpcError catch (e) {
      throw _mapRpcError(e);
    }
  }

  Future<Object?> _call(String method, Map<String, dynamic> params) async {
    try {
      return await client.request(method, params);
    } on ReevRpcError catch (e) {
      throw _mapRpcError(e);
    }
  }

  TransportError _mapRpcError(ReevRpcError e) {
    if (e.code == 'fault.subscription.contentRejected') {
      return TransportError(TransportErrorKind.contentRejected, 'SUBSCRIPTION_CONTENT_REJECTED ${e.message}');
    }
    if (e.code == 'fault.subscription.runtimeRestarted') {
      return TransportError(TransportErrorKind.runtimeRecycled, '${e.code}: ${e.message}');
    }
    return TransportError(TransportErrorKind.other, '${e.code}: ${e.message}');
  }

  void _onLost(String reason) {
    for (final s in _subs.values) {
      s.dead = true;
      s.recoveryDeadline?.cancel();
    }
    final ids = _subs.keys.toList();
    _subs.clear();
    _early.clear();
    _assembler.clear();
    for (final id in ids) {
      _signals.add(TransportSignal(TransportSignalKind.connectionLost, subscriptionId: id, message: reason));
    }
  }

  void _onEvent(ReevEvent e) {
    if (e.name != 'v4/conversation/frame') return;
    final ep = e.payload;
    if (ep is Map && ep['topic'] is String && (ep['topic'] as String).startsWith('sessions-index/')) return;
    final events = _assembler.accept(e.payload, clock.nowMs(), wireBytes: utf8JsonLength(e.payload));
    for (final ev in events) {
      switch (ev) {
        case AssemblyComplete c:
          final sub = _subs[c.subscriptionId];
          if (sub == null) {
            (_early[c.subscriptionId] ??= []).add(c);
            continue;
          }
          _deliver(sub, c);
        case AssemblyFault f:
          _onFault(f);
      }
    }
  }

  void _deliver(_Sub sub, AssemblyComplete c) {
    if (sub.dead) return;
    final f = c.frame;
    final payload = (f['payload'] as Map).cast<String, dynamic>();
    final toSeq = f['toSeq'] as int;
    final fromSeq = f['fromSeq'] as int;
    if (c.deliveryKind == 'recovery') {
      sub.recoveryInFlight = false;
      sub.recoveryDeadline?.cancel();
    } else if (c.deliveryKind == 'online' && sub.recoveryInFlight && payload['kind'] == 'deltas') {
      // OnlineDuringRecovery: the recovery frames will cover these
      diagnostics.add('dropped online delta ${fromSeq}->$toSeq during recovery sub=${sub.id}');
      return;
    }
    sub.invalidPayloadStrikes = 0;
    _lastSeq[sub.id] = toSeq;
    if (payload['kind'] == 'snapshot') {
      final snap = (payload['snapshot'] as Map).cast<String, dynamic>();
      final epoch = snap['logEpoch'] as String?;
      if (epoch != null) {
        sub.epoch = epoch;
        _epochBySession[sub.sessionId] = epoch;
      }
      sub.onFrame(sub.id, ConversationFrame.snapshot(ConversationSnapshot.fromJson(snap),
          toSeq: toSeq, delivery: c.deliveryKind));
    } else {
      final deltas = (payload['deltas'] as List).cast<Map<String, dynamic>>();
      sub.onFrame(sub.id, ConversationFrame.deltas(deltas,
          fromSeq: fromSeq, toSeq: toSeq, delivery: c.deliveryKind));
    }
  }

  void _onFault(AssemblyFault f) {
    diagnostics.add('assembly fault ${f.reasonCode} sub=${f.subscriptionId}');
    final sub = _subs[f.subscriptionId];
    if (sub == null || sub.dead) return;
    if (f.deterministic) {
      sub.invalidPayloadStrikes++;
      sub.recoveryInFlight = false;
      if (sub.invalidPayloadStrikes >= 2) {
        // terminal: re-delivery would be rejected again
        _signals.add(TransportSignal(TransportSignalKind.contentRejected,
            subscriptionId: sub.id, message: 'SUBSCRIPTION_CONTENT_REJECTED ${f.reasonCode}'));
        return;
      }
      unawaited(_resync(sub, force: true).catchError((Object _) {}));
      return;
    }
    if (sub.recoveryInFlight) return; // ResyncPending
    final seq = _lastSeq[sub.id];
    unawaited(_resync(sub, fromSeq: seq, force: seq == null).catchError((Object _) {}));
  }

  // last delivered seq per subscription, for assembly-fault resync
  final Map<String, int> _lastSeq = {};

  Future<void> dispose() async {
    await _evSub.cancel();
    await _lostSub.cancel();
    await _signals.close();
  }
}
