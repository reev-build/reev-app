import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/app_localization.dart';

/// Device network availability: the app's one source of truth for "can this
/// phone reach the internet right now".
///
/// Two different things are kept apart on purpose:
///  * this (the internet): only work that leaves the device needs it - model
///    calls, model discovery, the provider connectivity test.
///  * the hub link (connection_supervisor.dart): the loopback socket to the
///    on-device runtime, which needs no internet at all. Settings, skills,
///    sessions and the model list ride that one and must keep working while
///    this says offline.
enum NetworkAvailability {
  /// At least one link (wifi, mobile, ethernet, vpn) is up.
  online,

  /// The platform reports no link at all.
  offline,

  /// No answer (no plugin: tests, desktop, demo). Never blocks anything.
  unknown,
}

class NetworkState {
  const NetworkState({
    this.availability = NetworkAvailability.unknown,
    this.changedAt,
  });

  final NetworkAvailability availability;
  final DateTime? changedAt;

  bool get isOffline => availability == NetworkAvailability.offline;
  bool get isOnline => availability == NetworkAvailability.online;

  @override
  String toString() => 'NetworkState(${availability.name})';
}

/// Where [networkStateProvider] gets its answers. The platform implementation
/// is event driven ([changes] is the OS network callback); tests and hosts
/// without a plugin override this provider.
abstract class NetworkSource {
  Future<NetworkAvailability> read();

  /// Fires when the platform's link set changes. Errors end as `unknown`.
  ///
  /// Listen only after [read] answered: a stream nobody implements fails
  /// loudly when it is activated (see [NetworkStateNotifier._sync]).
  Stream<NetworkAvailability> get changes;
}

/// `ConnectivityManager` (Android) / `NWPathMonitor` (iOS) through
/// connectivity_plus: the OS pushes a callback on every link change, so there
/// is no poll loop. A build without the plugin (tests, desktop) reads as
/// `unknown` instead of pretending to know, and [NetworkStateNotifier] then
/// never subscribes to [changes].
class PlatformNetworkSource implements NetworkSource {
  PlatformNetworkSource([Connectivity? connectivity])
      : _c = connectivity ?? Connectivity();

  final Connectivity _c;

  static NetworkAvailability _map(List<ConnectivityResult> results) =>
      results.isEmpty || results.every((r) => r == ConnectivityResult.none)
          ? NetworkAvailability.offline
          : NetworkAvailability.online;

  @override
  Future<NetworkAvailability> read() async {
    try {
      return _map(await _c.checkConnectivity());
    } catch (_) {
      // MissingPluginException (no platform side) and anything else: unknown,
      // which gates nothing.
      return NetworkAvailability.unknown;
    }
  }

  @override
  Stream<NetworkAvailability> get changes async* {
    try {
      await for (final r in _c.onConnectivityChanged) {
        yield _map(r);
      }
    } catch (_) {
      yield NetworkAvailability.unknown;
    }
  }
}

final networkSourceProvider =
    Provider<NetworkSource>((_) => PlatformNetworkSource());

/// The single connectivity source of truth the rest of the app reads.
final networkStateProvider =
    NotifierProvider<NetworkStateNotifier, NetworkState>(NetworkStateNotifier.new);

class NetworkStateNotifier extends Notifier<NetworkState> {
  StreamSubscription<NetworkAvailability>? _sub;
  _ResumeObserver? _observer;
  bool _disposed = false;

  @override
  NetworkState build() {
    // A recompute disposes the previous state first (onDispose sets
    // _disposed), so a rebuild has to clear it again.
    _disposed = false;
    ref.watch(networkSourceProvider);
    // Android can stop delivering network callbacks while the process is in
    // the background; one read on resume re-syncs. That is a lifecycle hook,
    // not a timer.
    _observer = _ResumeObserver(_sync);
    WidgetsBinding.instance.addObserver(_observer!);
    unawaited(_sync());
    ref.onDispose(() {
      _disposed = true;
      unawaited(_sub?.cancel());
      _sub = null;
      final o = _observer;
      if (o != null) WidgetsBinding.instance.removeObserver(o);
    });
    return const NetworkState();
  }

  /// Read first, and only listen if the platform answered.
  ///
  /// An `unknown` answer means nothing is behind the method channel: widget
  /// tests, desktop, a build without the plugin. Subscribing anyway is what
  /// broke seven shell tests. Flutter's EventChannel reports the
  /// MissingPluginException raised while activating the stream through
  /// FlutterError, not through the stream, so no try/catch on our side
  /// contains it: the test fails. With no answer there is nothing to listen
  /// to, so we do not listen.
  Future<void> _sync() async {
    final source = ref.read(networkSourceProvider);
    final a = await source.read();
    if (_disposed) return;
    _apply(a);
    if (a == NetworkAvailability.unknown) return;
    _sub ??= source.changes.listen(_apply,
        onError: (Object _) {}, onDone: () => _sub = null);
  }

  void _apply(NetworkAvailability a) {
    if (a == state.availability) return;
    state = NetworkState(availability: a, changedAt: DateTime.now());
  }
}

class _ResumeObserver extends WidgetsBindingObserver {
  _ResumeObserver(this.onResume);
  final Future<void> Function() onResume;

  @override
  void didChangeAppLifecycleState(AppLifecycleState s) {
    if (s == AppLifecycleState.resumed) unawaited(onResume());
  }
}

/// Mounted once at the app root so the state is live before anything asks
/// (same pattern as settingsViewWatcherProvider).
final networkWatchProvider = Provider<void>((ref) {
  ref.watch(networkStateProvider);
});

/// Thin strip shown while the phone has no network. Hub-link loss has its own
/// strip (connection_supervisor.dart) and wins when both are true.
class OfflineStrip extends ConsumerWidget {
  const OfflineStrip({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (!ref.watch(networkStateProvider).isOffline) {
      return const SizedBox.shrink();
    }
    return Material(
      color: Theme.of(context).colorScheme.errorContainer,
      child: SafeArea(
        bottom: false,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
          // Generic "Offline" label from the catalog; the dedicated app-wide
          // key (appOfflineStrip) is listed for the l10n lane in the report.
          child: Text(context.r.projectOffline,
              key: const Key('offline-strip'),
              style: TextStyle(
                  color: Theme.of(context).colorScheme.onErrorContainer)),
        ),
      ),
    );
  }
}
