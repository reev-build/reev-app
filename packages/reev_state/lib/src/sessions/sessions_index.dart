import 'dart:async';

import 'package:riverpod/riverpod.dart';

import '../conversation/conversation_providers.dart' show clockProvider;
import '../core/errors.dart';
import '../core/scheduler.dart';
import '../core/workspace_key.dart';

const sessionsIndexTransientRetryDelaysMs = [250, 1000, 3000];
const sessionsIndexErrorRecoveryDelaysMs = [5000, 15000, 60000];

typedef SessionSummary = Map<String, dynamic>;

enum SessionsIndexStatus { idle, dormant, connecting, live, error }

class SessionsIndexState {
  const SessionsIndexState({
    this.workspaceId = '',
    this.logEpoch = '',
    this.seq = 0,
    this.sessions = const {},
    this.status = SessionsIndexStatus.idle,
    this.lastError,
  });
  final String workspaceId;
  final String logEpoch;
  final int seq;
  final Map<String, SessionSummary> sessions;
  final SessionsIndexStatus status;
  final String? lastError;

  SessionsIndexState copyWith({
    String? workspaceId,
    String? logEpoch,
    int? seq,
    Map<String, SessionSummary>? sessions,
    SessionsIndexStatus? status,
    Object? lastError = _k,
  }) =>
      SessionsIndexState(
        workspaceId: workspaceId ?? this.workspaceId,
        logEpoch: logEpoch ?? this.logEpoch,
        seq: seq ?? this.seq,
        sessions: sessions ?? this.sessions,
        status: status ?? this.status,
        lastError: identical(lastError, _k) ? this.lastError : lastError as String?,
      );

  /// Newest activity first (stable order for the sidebar).
  List<SessionSummary> get ordered {
    final l = sessions.values.toList();
    l.sort((a, b) =>
        ((b['lastActivityAt'] ?? 0) as num).compareTo((a['lastActivityAt'] ?? 0) as num));
    return l;
  }
}

const Object _k = Object();

class SessionsIndexFrame {
  const SessionsIndexFrame.snapshot(this.snapshot, {required this.toSeq})
      : deltas = null,
        fromSeq = 0;
  const SessionsIndexFrame.deltas(this.deltas, {required this.fromSeq, required this.toSeq})
      : snapshot = null;
  final Map<String, dynamic>? snapshot; // {workspaceId, logEpoch, sessions: [...]}
  final List<Map<String, dynamic>>? deltas;
  final int fromSeq, toSeq;
}

class ApplySessionsIndexResult {
  const ApplySessionsIndexResult(this.state, this.gap);
  final SessionsIndexState state;
  final bool gap;
}

/// Pure apply: snapshot replaces; deltas apply only when contiguous.
ApplySessionsIndexResult applySessionsIndexFrame(
    SessionsIndexState cur, SessionsIndexFrame f) {
  if (f.snapshot != null) {
    final s = f.snapshot!;
    final map = <String, SessionSummary>{
      for (final x in (s['sessions'] as List).cast<SessionSummary>()) x['sessionId'] as String: x,
    };
    return ApplySessionsIndexResult(
        cur.copyWith(
            workspaceId: s['workspaceId'] as String,
            logEpoch: s['logEpoch'] as String,
            seq: f.toSeq,
            sessions: map),
        false);
  }
  if (f.toSeq <= cur.seq) return ApplySessionsIndexResult(cur, false);
  if (f.fromSeq != cur.seq) return ApplySessionsIndexResult(cur, true);
  final map = {...cur.sessions};
  for (final d in f.deltas!) {
    if (d['op'] == 'session.upserted') {
      final s = d['session'] as SessionSummary;
      map[s['sessionId'] as String] = s;
    } else if (d['op'] == 'session.removed') {
      map.remove(d['sessionId']);
    }
  }
  return ApplySessionsIndexResult(cur.copyWith(seq: f.toSeq, sessions: map), false);
}

abstract class SessionsIndexTransport {
  Future<String> subscribe(String workspaceId,
      {required void Function(SessionsIndexFrame) onFrame});
  Future<void> unsubscribe(String subscriptionId);
}

final sessionsIndexTransportProvider = Provider<SessionsIndexTransport>(
    (ref) => throw UnimplementedError('override sessionsIndexTransportProvider'));

final sessionsIndexProvider =
    NotifierProvider.family<SessionsIndexNotifier, SessionsIndexState, WorkspaceKey>(
        SessionsIndexNotifier.new);

class SessionsIndexNotifier extends FamilyNotifier<SessionsIndexState, WorkspaceKey> {
  late Clock _clock;
  late SessionsIndexTransport _transport;
  String? _sub;
  int _gen = 0;
  int _attempt = 0;
  int _errAttempt = 0;
  Timer? _timer;
  bool _disposed = false;

  @override
  SessionsIndexState build(WorkspaceKey key) {
    _clock = ref.watch(clockProvider);
    _transport = ref.watch(sessionsIndexTransportProvider);
    ref.onDispose(() {
      _disposed = true;
      _timer?.cancel();
      final s = _sub;
      if (s != null) _transport.unsubscribe(s).catchError((_) {});
    });
    Future.microtask(connect);
    return SessionsIndexState(workspaceId: key.path, status: SessionsIndexStatus.connecting);
  }

  Future<void> connect() async {
    if (_disposed) return;
    final gen = ++_gen;
    _timer?.cancel();
    state = state.copyWith(status: SessionsIndexStatus.connecting, lastError: null);
    try {
      // Topic key is the workspaceId (identity || path), NOT the bare path.
      final wsId = arg.identity.trim().isEmpty ? arg.path : arg.identity.trim();
      // ignore: avoid_print
      print('reev.sessionsIndex subscribing wsId=$wsId');
      final id = await _transport.subscribe(wsId, onFrame: (f) {
        if (gen == _gen && !_disposed) handleFrame(f);
      });
      if (gen != _gen || _disposed) {
        unawaited(_transport.unsubscribe(id).catchError((_) {}));
        return;
      }
      final old = _sub;
      _sub = id;
      if (old != null && old != id) unawaited(_transport.unsubscribe(old).catchError((_) {}));
      _attempt = 0;
      _errAttempt = 0;
      state = state.copyWith(status: SessionsIndexStatus.live);
      // ignore: avoid_print
      print('reev.sessionsIndex live wsId=${arg.identity.isEmpty ? arg.path : arg.identity} sessions=${state.sessions.length}');
    } catch (e) {
      if (gen != _gen || _disposed) return;
      final err = TransportError.from(e);
      if (_attempt < sessionsIndexTransientRetryDelaysMs.length) {
        final d = sessionsIndexTransientRetryDelaysMs[_attempt++];
        _timer = _clock.after(Duration(milliseconds: d), connect);
        return;
      }
      state = state.copyWith(status: SessionsIndexStatus.error, lastError: err.message);
      // slow bounded recovery so a dead index heals without user action
      final d = sessionsIndexErrorRecoveryDelaysMs[
          _errAttempt.clamp(0, sessionsIndexErrorRecoveryDelaysMs.length - 1)];
      _errAttempt++;
      _timer = _clock.after(Duration(milliseconds: d), () {
        _attempt = 0;
        connect();
      });
    }
  }

  void handleFrame(SessionsIndexFrame f) {
    final r = applySessionsIndexFrame(state, f);
    if (r.gap) {
      unawaited(connect());
      return;
    }
    state = r.state.copyWith(status: SessionsIndexStatus.live);
  }
}
