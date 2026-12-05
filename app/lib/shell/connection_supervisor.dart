import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../l10n/app_localization.dart';
import 'background_notifier.dart' show runtimeRestartProvider;
import 'network_state.dart';

/// Keeps the hub socket alive after a good start. The WS client never
/// reconnects by itself, so after the first ready connection this watches the
/// state, retries `ensureConnected` with backoff, and after [restartAfter]
/// consecutive failures restarts the embedded runtime once (which re-fetches
/// {port, token} and re-keys the connected tree). [lost] drives the banner.
class ConnectionSupervisor {
  ConnectionSupervisor({
    required Stream<rs.ReevConnectionState> states,
    required this.connect,
    required this.isReady,
    this.restart,
    this.delays = const [
      Duration(milliseconds: 250),
      Duration(seconds: 1),
      Duration(seconds: 3),
      Duration(seconds: 8),
    ],
    this.restartAfter = 3,
  }) {
    _sub = states.listen(_onState);
    if (isReady()) _everReady = true;
  }

  final Future<void> Function() connect;
  final bool Function() isReady;
  final Future<void> Function()? restart;
  final List<Duration> delays;
  final int restartAfter;
  final ValueNotifier<bool> lost = ValueNotifier(false);
  late final StreamSubscription<rs.ReevConnectionState> _sub;
  bool _everReady = false;
  bool _running = false;
  bool _disposed = false;
  bool _restarted = false;

  void _onState(rs.ReevConnectionState s) {
    if (_disposed) return;
    if (s == rs.ReevConnectionState.ready) {
      _everReady = true;
      lost.value = false;
    } else if (s == rs.ReevConnectionState.disconnected && _everReady) {
      unawaited(recover());
    }
  }

  /// App came back to the foreground: re-check a socket that may have died.
  void onResume() {
    if (_everReady && !isReady()) unawaited(recover());
  }

  Future<void> recover() async {
    if (_running || _disposed) return;
    _running = true;
    lost.value = true;
    var fails = 0;
    try {
      while (!_disposed) {
        try {
          await connect();
          lost.value = false;
          return;
        } catch (_) {
          fails++;
        }
        if (fails >= restartAfter && !_restarted && restart != null) {
          _restarted = true;
          await restart!();
          return;
        }
        await Future<void>.delayed(delays[(fails - 1).clamp(0, delays.length - 1)]);
      }
    } finally {
      _running = false;
    }
  }

  void dispose() {
    _disposed = true;
    unawaited(_sub.cancel());
    lost.dispose();
  }
}

/// Wraps the app: runs a [ConnectionSupervisor] for the live WS client and
/// shows a thin "connection lost, reconnecting" strip while it is down.
class ReevConnectionHost extends ConsumerStatefulWidget {
  const ReevConnectionHost({super.key, required this.child});
  final Widget child;
  @override
  ConsumerState<ReevConnectionHost> createState() => _ConnHostState();
}

class _ConnHostState extends ConsumerState<ReevConnectionHost>
    with WidgetsBindingObserver {
  ConnectionSupervisor? _sup;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    final t = ref.read(rs.conversationTransportProvider);
    if (t is rs.ReevWsConversationTransport) {
      final c = t.client;
      _sup = ConnectionSupervisor(
        states: c.stateChanges,
        connect: c.ensureConnected,
        isReady: () => c.isReady,
        restart: ref.read(runtimeRestartProvider),
      );
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState s) {
    if (s == AppLifecycleState.resumed) _sup?.onResume();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _sup?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final sup = _sup;
    return Stack(children: [
      Positioned.fill(child: widget.child),
      PositionedDirectional(
        start: 0,
        end: 0,
        top: 0,
        // Two different strips, one slot: hub-link loss wins when both are
        // true (it is the one the user cannot fix from the device settings),
        // and the internet strip shows on its own even with no WS supervisor.
        child: sup == null
            ? const OfflineStrip()
            : ValueListenableBuilder<bool>(
                valueListenable: sup.lost,
                builder: (context, lost, _) =>
                    lost ? const _LostStrip() : const OfflineStrip(),
              ),
      ),
    ]);
  }
}

class _LostStrip extends StatelessWidget {
  const _LostStrip();
  @override
  Widget build(BuildContext context) => Material(
        color: Theme.of(context).colorScheme.errorContainer,
        child: SafeArea(
          bottom: false,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
            child: Text(context.r.composerConnectionLost,
                key: const Key('connection-lost-strip'),
                style: TextStyle(
                    color: Theme.of(context).colorScheme.onErrorContainer)),
          ),
        ),
      );
}
