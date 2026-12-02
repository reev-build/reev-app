import 'dart:async';
import 'dart:convert' show base64Decode, utf8;

import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

import 'host_services.dart';

/// logcat diagnostics for the terminal blank-output trace (BE request):
/// create/subscribe/write/event, one line each, no payload contents.
void _tlog(String m) => debugPrint('[HostTerminal] $m');

/// Push events from the hub (`{event:'host/event', payload:{channel,event,data}}`),
/// exposed by the live WS client; null in tests and fixtures.
final hostEventsProvider = Provider<Stream<rs.ReevEvent>?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  return t is rs.ReevWsConversationTransport ? t.client.events : null;
});

/// Connection state of the live WS client (reconnect resubscribe hook).
final hostConnectionStatesProvider =
    Provider<Stream<rs.ReevConnectionState>?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  return t is rs.ReevWsConversationTransport ? t.client.stateChanges : null;
});

/// Shared terminal manager; null until a WS transport is connected.
final hostTerminalsProvider = Provider<HostTerminals?>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  final m = HostTerminals(
    rpc,
    ref.watch(hostEventsProvider),
    connectionStates: ref.watch(hostConnectionStatesProvider),
  );
  ref.onDispose(m.close);
  return m;
});

/// One host terminal (host/terminal/create|write|resize|dispose).
///
/// Output arrives two ways, and a chunk goes to exactly one of them:
/// push events once the connection subscribed to the `terminal` channel
/// (the hub's event sink drains the buffer), or the `read` stopgap poll
/// when no event stream is available (service standalone, no sink).
class HostTerminal {
  HostTerminal._(this._rpc, this.id, this.shell);

  final HostRpc _rpc;

  /// Hub-side terminal id (`host/terminal/*` params key `id`).
  final String id;

  /// Resolved shell path reported by create.
  final String shell;

  final _out = StreamController<String>.broadcast();
  final _exit = Completer<int>();
  Timer? _poll;

  /// Terminal output chunks, in order.
  Stream<String> get output => _out.stream;

  /// Completes with the process exit code (once).
  Future<int> get exitCode => _exit.future;

  bool _disposed = false;

  /// Creates a terminal. When [events] is given the caller must already have
  /// subscribed the connection to the `terminal` channel (HostTerminals does);
  /// otherwise output is polled via `read` every [pollInterval].
  static Future<HostTerminal> create(
    HostRpc rpc, {
    required int cols,
    required int rows,
    String? cwd,
    Stream<rs.ReevEvent>? events,
    Duration pollInterval = const Duration(milliseconds: 250),
  }) async {
    _tlog('create request cols=$cols rows=$rows cwd=$cwd '
        'mode=${events != null ? 'events' : 'poll'}');
    final res = await rpc('host/terminal/create', {
      'cols': cols,
      'rows': rows,
      'cwd': ?cwd,
    });
    final j = res is Map ? res.cast<String, dynamic>() : const <String, dynamic>{};
    final t = HostTerminal._(rpc, '${j['id']}', '${j['shell'] ?? ''}');
    // Overlay 88: create also reports the spawn mode (pty|pipe).
    _tlog('create ok id=${t.id} shell=${t.shell} mode=${j['mode'] ?? '?'}');
    final sub = events?.listen(t._onEvent);
    t._eventsSub = sub;
    if (sub == null) {
      _tlog('id=${t.id} no event stream: polling read every ${pollInterval.inMilliseconds}ms');
      t._poll = Timer.periodic(pollInterval, (_) => t._readOnce());
    }
    return t;
  }

  StreamSubscription<rs.ReevEvent>? _eventsSub;

  void _onEvent(rs.ReevEvent e) {
    if (e.name != 'host/event' || e.payload is! Map) return;
    final p = (e.payload! as Map).cast<String, dynamic>();
    if (p['channel'] != 'terminal') return;
    final data = p['data'];
    if (data is! Map || '${data['id']}' != id) return;
    switch (p['event']) {
      case 'data':
        // Overlay 88: frames carrying an 'offset' cursor send the chunk as
        // base64 (binary-safe); older frames send the raw string.
        final raw = '${data['data'] ?? ''}';
        var s = raw;
        if (data.containsKey('offset')) {
          try {
            s = utf8.decode(base64Decode(raw), allowMalformed: true);
          } catch (_) {
            _tlog('event data id=$id base64 decode failed, using raw');
          }
        }
        _tlog('event data id=$id len=${s.length}');
        if (s.isNotEmpty && !_out.isClosed) _out.add(s);
      case 'exit':
        _tlog('event exit id=$id code=${data['exitCode']}');
        _finish((data['exitCode'] as num?)?.toInt() ?? -1);
      default:
        _tlog('event ${p['event']} id=$id (unhandled)');
    }
  }

  Future<void> _readOnce() async {
    if (_disposed) return;
    try {
      final res = await _rpc('host/terminal/read', {'id': id});
      final j = res is Map ? res.cast<String, dynamic>() : const <String, dynamic>{};
      final s = '${j['data'] ?? ''}';
      _tlog('poll read id=$id len=${s.length} exited=${j['exited']}');
      if (s.isNotEmpty && !_out.isClosed) _out.add(s);
      if (j['exited'] == true) _finish((j['exitCode'] as num?)?.toInt() ?? -1);
    } catch (err) {
      // A lost socket fails every pending request; the next tick retries.
      _tlog('poll read id=$id failed: ${err.runtimeType}');
    }
  }

  void _finish(int code) {
    _tlog('finish id=$id code=$code');
    if (!_exit.isCompleted) _exit.complete(code);
    _poll?.cancel();
    unawaited(_eventsSub?.cancel());
    if (!_out.isClosed) unawaited(_out.close());
  }

  Future<void> write(String data) async {
    _tlog('write id=$id len=${data.length}');
    try {
      await _rpc('host/terminal/write', {'id': id, 'data': data});
      _tlog('write ok id=$id');
    } catch (err) {
      _tlog('write failed id=$id: ${err.runtimeType}');
      rethrow;
    }
  }

  Future<void> resize(int cols, int rows) =>
      _rpc('host/terminal/resize', {'id': id, 'cols': cols, 'rows': rows});

  /// Kills the process and releases hub-side state. Safe to call twice.
  Future<void> dispose() async {
    if (_disposed) return;
    _disposed = true;
    _poll?.cancel();
    unawaited(_eventsSub?.cancel());
    _tlog('dispose id=$id');
    try {
      await _rpc('host/terminal/dispose', {'id': id});
    } finally {
      if (!_exit.isCompleted) _exit.complete(-1);
      if (!_out.isClosed) unawaited(_out.close());
    }
  }
}

/// Owns the connection-wide `terminal` channel subscription (the hub keeps a
/// per-connection channel set) so several terminals share one subscribe and
/// the unsubscribe only fires when the last one is disposed. When
/// [connectionStates] is given, a return to ready re-subscribes (the hub
/// drops subscriptions on disconnect; terminal state itself survives).
class HostTerminals {
  HostTerminals(this._rpc, this._events,
      {Stream<rs.ReevConnectionState>? connectionStates}) {
    _stateSub = connectionStates?.listen((s) {
      if (s == rs.ReevConnectionState.ready && _live > 0) {
        _tlog('connection ready again: resubscribe');
        _subscribe();
      }
    });
  }

  final HostRpc _rpc;
  final Stream<rs.ReevEvent>? _events;
  StreamSubscription<rs.ReevConnectionState>? _stateSub;
  int _live = 0;

  Future<void> _subscribe() async {
    _tlog('host/_subscribe channels=[terminal]');
    try {
      await _rpc('host/_subscribe', {
        'channels': ['terminal'],
      });
      _tlog('subscribe ok');
    } catch (err) {
      _tlog('subscribe failed: ${err.runtimeType}');
      rethrow;
    }
  }

  Future<HostTerminal> create({
    required int cols,
    required int rows,
    String? cwd,
    Duration pollInterval = const Duration(milliseconds: 250),
  }) async {
    if (_live++ == 0 && _events != null) {
      await _subscribe();
    }
    try {
      final t = await HostTerminal.create(
        _rpc,
        cols: cols,
        rows: rows,
        cwd: cwd,
        events: _events,
        pollInterval: pollInterval,
      );
      unawaited(t.exitCode.whenComplete(_release));
      return t;
    } catch (_) {
      _release();
      rethrow;
    }
  }

  void _release() {
    if (--_live == 0 && _events != null) {
      _tlog('host/_unsubscribe channels=[terminal]');
      unawaited(_rpc('host/_unsubscribe', {
        'channels': ['terminal'],
      }));
    }
  }

  /// Stops reconnect resubscription; live terminals are not disposed.
  Future<void> close() => _stateSub?.cancel() ?? Future.value();
}
