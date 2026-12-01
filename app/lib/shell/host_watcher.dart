import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

import 'host_services.dart';
import 'host_terminal.dart';
import 'services.dart';
import 'side_pane_tabs.dart';

/// One workspace file event (host/file-watcher): type is
/// add | addDir | change | unlink | unlinkDir.
class HostFsEvent {
  const HostFsEvent(this.type, this.path);
  final String type;
  final String path;
}

/// One host file-watcher (host/file-watcher/watch|unwatch, poll stopgap).
/// Push: `{channel:'file-watcher', event:'events', data:{id,events:[...]}}`.
class HostFileWatcher {
  HostFileWatcher._(this._rpc, this.id);

  final HostRpc _rpc;
  final String id;
  final _events = StreamController<HostFsEvent>.broadcast();
  StreamSubscription<rs.ReevEvent>? _sub;
  Timer? _poll;
  bool _disposed = false;

  Stream<HostFsEvent> get events => _events.stream;

  static Future<HostFileWatcher> watch(
    HostRpc rpc, {
    required String path,
    Stream<rs.ReevEvent>? events,
    Duration pollInterval = const Duration(milliseconds: 500),
  }) async {
    if (events != null) {
      await rpc('host/_subscribe', {
        'channels': ['file-watcher'],
      });
    }
    final res = await rpc('host/file-watcher/watch', {'path': path});
    final j = res is Map ? res.cast<String, dynamic>() : const <String, dynamic>{};
    final w = HostFileWatcher._(rpc, '${j['id']}');
    w._sub = events?.listen(w._onEvent);
    if (events == null) {
      w._poll = Timer.periodic(pollInterval, (_) => w._pollOnce());
    }
    return w;
  }

  void _onEvent(rs.ReevEvent e) {
    if (e.name != 'host/event' || e.payload is! Map) return;
    final p = (e.payload! as Map).cast<String, dynamic>();
    if (p['channel'] != 'file-watcher' || p['event'] != 'events') return;
    final data = p['data'];
    if (data is! Map || '${data['id']}' != id) return;
    _emitAll(data['events']);
  }

  Future<void> _pollOnce() async {
    if (_disposed) return;
    try {
      final res = await _rpc('host/file-watcher/poll', {'id': id});
      final j = res is Map ? res.cast<String, dynamic>() : const <String, dynamic>{};
      _emitAll(j['events']);
    } catch (_) {
      // Lost socket: the next tick retries.
    }
  }

  void _emitAll(Object? list) {
    if (list is! List || _events.isClosed) return;
    for (final e in list) {
      if (e is Map) _events.add(HostFsEvent('${e['type']}', '${e['path']}'));
    }
  }

  Future<void> dispose() async {
    if (_disposed) return;
    _disposed = true;
    _poll?.cancel();
    unawaited(_sub?.cancel());
    try {
      await _rpc('host/file-watcher/unwatch', {'id': id});
      await _rpc('host/_unsubscribe', {
        'channels': ['file-watcher'],
      });
    } finally {
      if (!_events.isClosed) unawaited(_events.close());
    }
  }
}

/// Watcher for the active workspace, alive while the side pane is shown.
/// Each event batch bumps [workspaceFsTickProvider], which the explorer and
/// the git pane listen to (app-side debounce on top of the hub's 150ms).
final hostWatcherProvider = FutureProvider<HostFileWatcher?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  final events = ref.watch(hostEventsProvider);
  final ws = ref.watch(activeWorkspacePathProvider);
  if (rpc == null || ws == null) return null;
  final w = await HostFileWatcher.watch(rpc, path: ws, events: events);
  ref.onDispose(w.dispose);
  Timer? debounce;
  final sub = w.events.listen((_) {
    debounce?.cancel();
    debounce = Timer(const Duration(milliseconds: 200), () {
      ref.read(workspaceFsTickProvider.notifier).state++;
    });
  });
  ref.onDispose(() {
    debounce?.cancel();
    unawaited(sub.cancel());
  });
  return w;
});
