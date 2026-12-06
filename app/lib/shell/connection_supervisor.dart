import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_state/reev_state.dart' as rs;

import '../l10n/app_localization.dart';
import 'background_notifier.dart'
    show reevRuntimeChannelProvider, runtimeRestartProvider;
import 'network_state.dart';

/// Keeps the hub socket alive, including the first one. The WS client never
/// reconnects by itself (its own doc leaves that to subscribers), so this
/// watches the state, retries `ensureConnected` with backoff, and after
/// [restartAfter] consecutive failures restarts the embedded runtime once
/// (which re-fetches {port, token} and re-keys the connected tree). [lost]
/// drives the banner - from the first failed connect, not only after a ready
/// one, because a first connect that fails is the same down hub to the user.
class ConnectionSupervisor {
  ConnectionSupervisor({
    required Stream<rs.ReevConnectionState> states,
    required this.connect,
    required this.isReady,
    this.restart,
    this.stoppedByUser,
    this.start,
    this.delays = const [
      Duration(milliseconds: 250),
      Duration(seconds: 1),
      Duration(seconds: 3),
      Duration(seconds: 8),
    ],
    this.restartAfter = 3,
  }) {
    _sub = states.listen(_onState);
    if (isReady()) everReady.value = true;
  }

  final Future<void> Function() connect;
  final bool Function() isReady;
  final Future<void> Function()? restart;

  /// Native truth for "the user stopped the hub". While true a dead socket is
  /// a deliberate state, not a failure: no retries, no banner, no automatic
  /// restart. It has to be checked BEFORE the native state, because a stopped
  /// hub reports `starting` (no endpoint, no error) and would otherwise look
  /// exactly like a slow start and retry forever.
  final Future<bool> Function()? stoppedByUser;

  /// Explicit start behind the stopped strip's button.
  final Future<void> Function()? start;
  final List<Duration> delays;
  final int restartAfter;
  final ValueNotifier<bool> lost = ValueNotifier(false);

  /// The hub is down because the user stopped it. Drives a stopped strip with
  /// an explicit Start instead of a reconnect banner.
  final ValueNotifier<bool> stopped = ValueNotifier(false);

  /// Whether a connection has ever been ready. Gates the strip's WORDING, not
  /// the retry: before the first ready the hub is not lost, it is still
  /// connecting, so the strip says what the splash says; after a ready it is
  /// lost. No new copy either way - both sentences already ship.
  final ValueNotifier<bool> everReady = ValueNotifier(false);
  late final StreamSubscription<rs.ReevConnectionState> _sub;
  bool _running = false;
  bool _disposed = false;
  bool _restarted = false;

  /// A hub that is not answering is the supervisor's to retry, whoever noticed
  /// it first. This used to retry only after a `ready` it had already seen
  /// (`_everReady`), on the theory that the bootstrap owned the first load - but
  /// the client leaves reconnecting to its subscribers (reev_ws_client.dart),
  /// so the first connect that failed had no owner: no retry, no banner, and a
  /// home screen saying the workspaces failed with nothing working on it.
  void _onState(rs.ReevConnectionState s) {
    if (_disposed) return;
    if (s == rs.ReevConnectionState.ready) {
      everReady.value = true;
      lost.value = false;
    } else if (s == rs.ReevConnectionState.disconnected) {
      unawaited(recover());
    }
  }

  /// App came back to the foreground: re-check a socket that may have died.
  ///
  /// Re-arms the single restart attempt first. A restart started from the
  /// background can be refused by the platform (startForegroundService is not
  /// allowed there on API 31+), which used to spend the one attempt and leave
  /// the app unable to ever recover.
  void onResume() {
    _restarted = false;
    if (!isReady()) unawaited(recover());
  }

  /// The user asked to start the hub again from the stopped strip.
  Future<void> startExplicitly() async {
    stopped.value = false;
    _restarted = false;
    final s = start ?? restart;
    if (s != null) {
      try {
        await s();
      } catch (_) {
        // The supervisor's own retries and the strip report the outcome.
      }
    }
    unawaited(recover());
  }

  /// True when the native side says the user stopped the hub. A check that
  /// fails (no plugin, desktop, tests) is "not stopped": the ordinary
  /// reconnect path must keep working where the flag does not exist.
  Future<bool> _userStopped() async {
    final f = stoppedByUser;
    if (f == null) return false;
    try {
      return await f();
    } catch (_) {
      return false;
    }
  }

  Future<void> recover() async {
    if (_running || _disposed) return;
    _running = true;
    var fails = 0;
    try {
      // A hub the user stopped is not a failure to reconnect to. Saying so
      // here is what makes Stop look like Stop instead of four seconds of
      // retries and a silent restart.
      if (await _userStopped()) {
        _restarted = false;
        stopped.value = true;
        lost.value = false;
        return;
      }
      stopped.value = false;
      lost.value = true;
      while (!_disposed) {
        try {
          await connect();
          lost.value = false;
          return;
        } catch (_) {
          fails++;
        }
        if (fails >= restartAfter && !_restarted && restart != null) {
          // The stop can land between the last failure and the restart.
          if (await _userStopped()) {
            _restarted = false;
            stopped.value = true;
            lost.value = false;
            return;
          }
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
    stopped.dispose();
    everReady.dispose();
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
        // Native truth for "the user stopped this", checked before the state
        // (a stopped hub still reports `starting`).
        stoppedByUser: () async =>
            (await ref.read(reevRuntimeChannelProvider).startState())
                .stoppedByUser,
        start: ref.read(runtimeRestartProvider),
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
            // A hub the user stopped is not a lost connection: it gets its own
            // strip and an explicit Start, and it outranks the lost strip
            // because nothing is being retried behind it.
            : ValueListenableBuilder<bool>(
                valueListenable: sup.stopped,
                builder: (context, stopped, _) => stopped
                    ? HubStoppedStrip(
                        onStart: () => unawaited(sup.startExplicitly()))
                    : ValueListenableBuilder<bool>(
                        valueListenable: sup.lost,
                        builder: (context, lost, _) => !lost
                            ? const OfflineStrip()
                            : ValueListenableBuilder<bool>(
                                valueListenable: sup.everReady,
                                builder: (context, ready, _) =>
                                    _LostStrip(connecting: !ready),
                              ),
                      ),
              ),
      ),
    ]);
  }
}

/// The hub is down because the user stopped it. Says what that means for
/// their work and offers the one action that helps; it deliberately does not
/// look like the reconnect banner, because nothing is being retried.
class HubStoppedStrip extends StatelessWidget {
  const HubStoppedStrip({super.key, required this.onStart});

  final VoidCallback onStart;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return Material(
      color: colors.surfaceContainerHighest,
      child: SafeArea(
        bottom: false,
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(16, 2, 8, 2),
          child: Row(children: [
            Expanded(
              child: Text(
                context.r.runtimeHubStoppedBody,
                key: const Key('hub-stopped-strip'),
                style: TextStyle(color: colors.onSurfaceVariant, fontSize: 12),
              ),
            ),
            TextButton(
              key: const Key('hub-stopped-start'),
              onPressed: onStart,
              child: Text(context.r.runtimeHubStoppedStart),
            ),
          ]),
        ),
      ),
    );
  }
}

class _LostStrip extends StatelessWidget {
  const _LostStrip({required this.connecting});

  /// Before the first ready there was no connection to lose: the strip says
  /// what the splash says (the same label launch.dart renders for
  /// startingServices/waiting) rather than "Connection lost" about a
  /// connection that never was. After a ready it keeps that sentence.
  final bool connecting;

  @override
  Widget build(BuildContext context) => Material(
        color: Theme.of(context).colorScheme.errorContainer,
        child: SafeArea(
          bottom: false,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
            child: Text(
                connecting
                    ? context.r.startupGlobalStartingServices
                    : context.r.composerConnectionLost,
                key: const Key('connection-lost-strip'),
                style: TextStyle(
                    color: Theme.of(context).colorScheme.onErrorContainer)),
          ),
        ),
      );
}
