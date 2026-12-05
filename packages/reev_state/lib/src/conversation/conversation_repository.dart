import 'dart:async';

import '../core/errors.dart';
import '../core/scheduler.dart';
import 'apply.dart';
import 'models.dart';
import 'transport.dart';

/// Resubscribe backoff for runtime-recycle errors (ms), then a manual retry.
const runtimeRecycleRetryDelaysMs = [250, 1000, 3000, 8000];

/// After an `accepted` ACK for these commands, the input row must appear in
/// the projection within this window or we recover by resubscribing. The
/// command is NEVER replayed.
const acceptedInputProjectionGraceMs = 2000;
const acceptedInputCommandTypes = {'sendText', 'editUserQuery'};

bool requiresAcceptedInputProjection(String type) => acceptedInputCommandTypes.contains(type);

/// Command ids a snapshot proves are accounted for, in the two shapes the
/// reconcile needs: [acked] (the server still lists it, or a user row exists)
/// and [inputIds] (it is queued, or a real user row exists). One definition,
/// shared by the optimistic-command reconcile and the crash-recovery banner.
({Set<String> acked, Set<String> inputIds}) commandConfirmation(
    ConversationSnapshot s) {
  final acked = <String>{
    for (final c in s.pendingCommands)
      if (c['commandId'] is String) c['commandId'] as String,
  };
  final inputIds = <String>{};
  for (final i in s.queueItems) {
    final id = i['sourceCommandId'];
    if (id is String) inputIds.add(id);
  }
  for (final r in s.rows.window) {
    if (r['kind'] == 'userInput' && r['sourceCommandId'] is String) {
      acked.add(r['sourceCommandId'] as String);
      if (r['origin'] == 'realUser') inputIds.add(r['sourceCommandId'] as String);
    }
  }
  return (acked: acked, inputIds: inputIds);
}

enum ConversationStatus { connecting, live, error, closed }

class ConversationState {
  const ConversationState({
    this.status = ConversationStatus.connecting,
    this.snapshot,
    this.subscriptionId,
    this.lastError,
    this.optimisticCommands = const [],
    this.loadingOlder = false,
    this.planDirectoryRevision = 0,
    this.turnNavigatorDirectoryRevision = 0,
  });
  final ConversationStatus status;
  final ConversationSnapshot? snapshot;
  final String? subscriptionId;
  final String? lastError;
  final List<OptimisticCommand> optimisticCommands;
  final bool loadingOlder;
  final int planDirectoryRevision;
  final int turnNavigatorDirectoryRevision;

  ConversationState copyWith({
    ConversationStatus? status,
    ConversationSnapshot? snapshot,
    Object? subscriptionId = _k,
    Object? lastError = _k,
    List<OptimisticCommand>? optimisticCommands,
    bool? loadingOlder,
    int? planDirectoryRevision,
    int? turnNavigatorDirectoryRevision,
  }) =>
      ConversationState(
        status: status ?? this.status,
        snapshot: snapshot ?? this.snapshot,
        subscriptionId: identical(subscriptionId, _k) ? this.subscriptionId : subscriptionId as String?,
        lastError: identical(lastError, _k) ? this.lastError : lastError as String?,
        optimisticCommands: optimisticCommands ?? this.optimisticCommands,
        loadingOlder: loadingOlder ?? this.loadingOlder,
        planDirectoryRevision: planDirectoryRevision ?? this.planDirectoryRevision,
        turnNavigatorDirectoryRevision:
            turnNavigatorDirectoryRevision ?? this.turnNavigatorDirectoryRevision,
      );
}

const Object _k = Object();

/// Sole writer of conversation truth (rule 1, rule 5). Snapshot replaces,
/// delta applies only when `fromSeq == snapshot.seq`, gaps trigger recovery.
/// Delta frames are coalesced: queued and applied in order on the next frame
/// tick with one published state per tick (rule 8).
class ConversationRepository {
  ConversationRepository({
    required this.sessionId,
    required this.transport,
    required this.clock,
    required this.onState,
  });

  final String sessionId;
  final ConversationTransport transport;
  final Clock clock;
  final void Function(ConversationState) onState;

  ConversationState _state = const ConversationState();
  ConversationState get state => _state;

  int _generation = 0;
  bool _closed = false;
  bool _publishQueued = false;
  bool _flushQueued = false;
  int _retryAttempt = 0;
  Timer? _retryTimer;
  bool _recoveryInFlight = false;
  final List<ConversationFrame> _pendingDeltas = [];
  final Map<String, Timer> _acceptedTimers = {};
  int publishCount = 0; // diagnostics + tests (one publish per frame tick)
  StreamSubscription<TransportSignal>? _signalSub;

  void _listenSignals() {
    final t = transport;
    if (_signalSub != null || t is! SignalingTransport) return;
    _signalSub = (t as SignalingTransport).signals.listen(_onSignal);
  }

  void _onSignal(TransportSignal s) {
    if (_closed) return;
    final mine = _state.subscriptionId;
    if (mine == null || s.subscriptionId != mine) return;
    switch (s.kind) {
      case TransportSignalKind.connectionLost:
        // The socket died under a live subscription: same path as a runtime recycle
        // (250/1000/3000/8000 ms, then manual retry). Resume uses the current seq.
        _clearRetry();
        _recoveryInFlight = false;
        _handleConnectError(
            TransportError(TransportErrorKind.runtimeRecycled, 'fault.websocket.connectionClosed: ${s.message}'),
            ++_generation);
      case TransportSignalKind.contentRejected:
        _generation++;
        _clearRetry();
        _set(_state.copyWith(status: ConversationStatus.error, lastError: s.message));
    }
  }

  void _set(ConversationState s) {
    _state = s;
    if (_publishQueued) return;
    _publishQueued = true;
    clock.scheduleFrame(() {
      _publishQueued = false;
      if (_closed && _state.status != ConversationStatus.closed) return;
      publishCount++;
      onState(_state);
    });
  }

  Future<void> connect({bool forceSnapshot = false}) async {
    if (_closed) return;
    _listenSignals();
    final gen = ++_generation;
    _clearRetry();
    _set(_state.copyWith(status: ConversationStatus.connecting, lastError: null));
    final prior = _state.subscriptionId;
    try {
      final ack = await transport.subscribe(
        sessionId,
        sinceSeq: forceSnapshot ? null : _state.snapshot?.seq,
        forceSnapshot: forceSnapshot,
        onFrame: (sid, f) {
          if (gen != _generation || _closed) return;
          handleFrame(f, subscribeMode: f.delivery == 'online' ? null : 'initial');
        },
      );
      if (gen != _generation || _closed) {
        // superseded: drop the stale subscription so the server does not hang on to it
        unawaited(_safeUnsub(ack.subscriptionId));
        return;
      }
      if (prior != null && prior != ack.subscriptionId) unawaited(_safeUnsub(prior));
      _retryAttempt = 0;
      _set(_state.copyWith(subscriptionId: ack.subscriptionId, status: ConversationStatus.live));
    } catch (e) {
      if (gen != _generation || _closed) return;
      _handleConnectError(TransportError.from(e), gen);
    }
  }

  void _handleConnectError(TransportError err, int gen) {
    if (err.isContentFault) {
      // deterministic: never retry forever
      _set(_state.copyWith(status: ConversationStatus.error, lastError: err.message));
      return;
    }
    if (err.isRuntimeRecycle && _retryAttempt < runtimeRecycleRetryDelaysMs.length) {
      final delay = runtimeRecycleRetryDelaysMs[_retryAttempt++];
      _set(_state.copyWith(status: ConversationStatus.connecting));
      _retryTimer = clock.after(Duration(milliseconds: delay), () {
        if (gen == _generation && !_closed) connect();
      });
      return;
    }
    _set(_state.copyWith(status: ConversationStatus.error, lastError: err.message));
  }

  /// Manual retry from the error panel; resets the backoff.
  Future<void> retry() {
    _retryAttempt = 0;
    return connect(forceSnapshot: _state.snapshot == null);
  }

  Future<void> _safeUnsub(String id) async {
    try {
      await transport.unsubscribe(id);
    } catch (_) {/* cleanup must never surface */}
  }

  void _clearRetry() {
    _retryTimer?.cancel();
    _retryTimer = null;
  }

  // ---- frames ----

  void handleFrame(ConversationFrame f, {String? subscribeMode}) {
    if (_closed) return;
    if (f.isSnapshot) {
      _pendingDeltas.clear();
      _applyFrame(f, subscribeMode: subscribeMode);
      return;
    }
    if (subscribeMode != null) {
      _applyFrame(f, subscribeMode: subscribeMode); // initial/resume frames apply now
      return;
    }
    _pendingDeltas.add(f);
    if (_flushQueued) return;
    _flushQueued = true;
    clock.scheduleFrame(() {
      _flushQueued = false;
      final q = List.of(_pendingDeltas);
      _pendingDeltas.clear();
      for (final fr in q) {
        _applyFrame(fr, subscribeMode: null);
      }
    });
  }

  void _applyFrame(ConversationFrame f, {required String? subscribeMode}) {
    if (f.isSnapshot) {
      _set(_state.copyWith(
        snapshot: f.snapshot!.copyWith(seq: f.toSeq),
        planDirectoryRevision: _state.planDirectoryRevision + 1,
        turnNavigatorDirectoryRevision: _state.turnNavigatorDirectoryRevision + 1,
      ));
      _recoveryInFlight = false;
      _reconcile(_state.snapshot!);
      return;
    }
    final cur = _state.snapshot;
    // 2a: late/duplicate frames are dropped silently
    if (cur != null && f.toSeq <= cur.seq) {
      _recoveryInFlight = false;
      return;
    }
    if (cur == null || f.fromSeq != cur.seq) {
      // 2: gap, do not guess. Resume frame that still gaps => force snapshot.
      if (subscribeMode != null) {
        unawaited(connect(forceSnapshot: true));
      } else {
        requestRecovery();
      }
      return;
    }
    final applied = applyDeltas(cur, f.deltas!).copyWith(seq: f.toSeq);
    final removed = f.deltas!
        .where((d) => d['op'] == 'row.removed')
        .map((d) => d['fromRowId'] as int);
    final navTouched = f.deltas!.any(_touchesRealUserInput) || removed.isNotEmpty;
    final planTouched = f.deltas!.any(_touchesPlan);
    _set(_state.copyWith(
      snapshot: applied,
      planDirectoryRevision: _state.planDirectoryRevision + (planTouched ? 1 : 0),
      turnNavigatorDirectoryRevision: _state.turnNavigatorDirectoryRevision + (navTouched ? 1 : 0),
    ));
    _recoveryInFlight = false;
    _reconcile(applied);
  }

  static bool _touchesRealUserInput(Map<String, dynamic> d) {
    if (d['op'] != 'row.appended' && d['op'] != 'row.upserted') return false;
    final r = d['row'] as Map?;
    return r != null && r['kind'] == 'userInput' && r['origin'] == 'realUser';
  }

  static bool _touchesPlan(Map<String, dynamic> d) {
    final r = d['row'] as Map?;
    return (d['op'] == 'row.appended' || d['op'] == 'row.upserted') &&
        r != null &&
        r['kind'] == 'toolCall' &&
        (r['toolName'] == 'ExitPlanMode' || r['isPlan'] == true);
  }

  /// Same-subscription recovery; one flight at a time. Failure to recover
  /// falls back to a forced full snapshot resubscribe.
  void requestRecovery() {
    if (_closed || _recoveryInFlight) return;
    final sub = _state.subscriptionId;
    final seq = _state.snapshot?.seq;
    if (sub == null || seq == null) {
      unawaited(connect(forceSnapshot: true));
      return;
    }
    _recoveryInFlight = true;
    transport.recover(sub, fromSeq: seq).catchError((Object e) {
      _recoveryInFlight = false;
      if (!_closed) unawaited(connect(forceSnapshot: true));
    });
  }

  // ---- optimistic overlay + accepted input watchdog ----

  void markCommandPending(OptimisticCommand c) {
    if (_closed) return;
    _set(_state.copyWith(optimisticCommands: [..._state.optimisticCommands, c]));
  }

  final Map<String, String> _inputIds = {}; // commandId -> ack result.inputId

  bool _hasAcceptedInput(ConversationSnapshot? s, String commandId) {
    if (s == null) return false;
    final inputId = _inputIds[commandId];
    if (s.queueItems.any((i) => i['sourceCommandId'] == commandId)) return true;
    // Engine-stamped user rows carry no sourceCommandId; their turnId equals
    // the ack's result.inputId (emulator frame capture, 2026-12-02).
    return s.rows.window.any((r) =>
        r['kind'] == 'userInput' &&
        r['origin'] == 'realUser' &&
        (r['sourceCommandId'] == commandId || (inputId != null && r['turnId'] == inputId)));
  }

  void expectAcceptedInputProjection(String commandId, {String? inputId}) {
    if (inputId != null) _inputIds[commandId] = inputId;
    if (_closed || _acceptedTimers.containsKey(commandId)) return;
    final cmd = _state.optimisticCommands.where((c) => c.commandId == commandId).firstOrNull;
    if (cmd == null || !requiresAcceptedInputProjection(cmd.type)) return;
    if (_hasAcceptedInput(_state.snapshot, commandId)) {
      settleCommand(commandId);
      return;
    }
    _acceptedTimers[commandId] =
        clock.after(const Duration(milliseconds: acceptedInputProjectionGraceMs), () {
      _acceptedTimers.remove(commandId);
      if (_closed || !_state.optimisticCommands.any((c) => c.commandId == commandId)) return;
      if (_hasAcceptedInput(_state.snapshot, commandId)) {
        settleCommand(commandId);
        return;
      }
      requestRecovery(); // recover only; never replay the command
    });
  }

  /// Local stop fallback (emulator a4238f1): a stop command that times out
  /// (socket recycle, hub never ACKed) must not leave the UI spinning
  /// forever. Clears the running bits in the local snapshot only; the next
  /// real snapshot/state.updated wins either way.
  void markStoppedLocally() {
    if (_closed) return;
    final s = _state.snapshot;
    if (s == null) return;
    final control = s.rest['control'];
    if (control is! Map) return;
    if (control['phase'] != 'running' && control['canStop'] != true) return;
    _set(_state.copyWith(
        snapshot: ConversationSnapshot(
      seq: s.seq,
      rows: s.rows,
      workflowRuns: s.workflowRuns,
      rest: {
        ...s.rest,
        'control': {
          ...control.cast<String, dynamic>(),
          'phase': 'interrupted',
          'canStop': false,
        },
      },
    )));
  }

  /// Dismiss a turn's error banner. The reference clears the control's error
  /// state on dismiss, not just the widget (ChatErrorBanner.tsx onDismiss over
  /// snapshot.control.lastError), so the banner cannot come back on the next
  /// render. The hub keeps `lastError` until the next turn, so this writes the
  /// local snapshot; a later real snapshot wins, and the controller remembers
  /// the dismissed failure for that case.
  void clearLastError() {
    if (_closed) return;
    final s = _state.snapshot;
    if (s == null) return;
    final control = s.rest['control'];
    if (control is! Map || control['lastError'] == null) return;
    _set(_state.copyWith(
        snapshot: ConversationSnapshot(
      seq: s.seq,
      rows: s.rows,
      workflowRuns: s.workflowRuns,
      rest: {
        ...s.rest,
        'control': {...control.cast<String, dynamic>(), 'lastError': null},
      },
    )));
  }

  void settleCommand(String commandId) {
    _inputIds.remove(commandId);
    _acceptedTimers.remove(commandId)?.cancel();
    final remaining = _state.optimisticCommands.where((c) => c.commandId != commandId).toList();
    if (remaining.length != _state.optimisticCommands.length) {
      _set(_state.copyWith(optimisticCommands: remaining));
    }
  }

  void _reconcile(ConversationSnapshot s) {
    if (_state.optimisticCommands.isNotEmpty) {
      final (:acked, :inputIds) = commandConfirmation(s);
      final remaining = _state.optimisticCommands
          .where((c) => requiresAcceptedInputProjection(c.type)
              ? !inputIds.contains(c.commandId)
              : !acked.contains(c.commandId))
          .toList();
      if (remaining.length != _state.optimisticCommands.length) {
        _set(_state.copyWith(optimisticCommands: remaining));
      }
    }
    for (final id in _acceptedTimers.keys.toList()) {
      if (_hasAcceptedInput(s, id)) settleCommand(id);
    }
  }

  // ---- history paging ----

  Future<void> loadOlder({int limit = 60}) async {
    final s = _state.snapshot;
    if (_closed || s == null || _state.loadingOlder || !hasOlderRows(s)) return;
    _set(_state.copyWith(loadingOlder: true));
    try {
      final fetched = await transport.rowsRange(sessionId,
          beforeRowId: rowId(s.rows.window.first), limit: limit);
      final cur = _state.snapshot ?? s;
      final merged = mergeOlderRows(cur.rows.window, fetched);
      if (merged != null) {
        // evict from the OLD side only when fetching older would otherwise grow past cap
        final bounded = evictExcessOlderRows(merged);
        _set(_state.copyWith(snapshot: cur.copyWith(rows: cur.rows.copyWith(window: bounded))));
      }
    } finally {
      _set(_state.copyWith(loadingOlder: false));
    }
  }

  Future<void> close() async {
    if (_closed) return;
    _closed = true;
    _generation++;
    _clearRetry();
    unawaited(_signalSub?.cancel());
    for (final t in _acceptedTimers.values) {
      t.cancel();
    }
    _acceptedTimers.clear();
    final sub = _state.subscriptionId;
    _state = _state.copyWith(status: ConversationStatus.closed, subscriptionId: null);
    onState(_state);
    if (sub != null) await _safeUnsub(sub);
  }
}
