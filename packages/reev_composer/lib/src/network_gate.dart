import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Whether the composer may hand a send to the transport.
///
/// The composer package cannot see the app's connectivity source of truth, so
/// the app overrides [composerNetworkGateProvider] with it
/// (app/lib/shell/network_state.dart). The default allows every send, which is
/// today's behaviour for tests, desktop, the demo build and any host that has
/// not wired connectivity yet.
class ComposerNetworkGate {
  const ComposerNetworkGate({this.offline = false});
  const ComposerNetworkGate.alwaysOnline() : offline = false;

  /// True only when the platform reports no network at all. "Unknown" is not
  /// offline: a platform that cannot answer must never block sending.
  final bool offline;
}

final composerNetworkGateProvider = Provider<ComposerNetworkGate>(
    (_) => const ComposerNetworkGate.alwaysOnline());
