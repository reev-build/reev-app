import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'background_notifier.dart' show reevRuntimeChannelProvider;
import 'busy_aggregator.dart';
import 'runtime_channel.dart';

/// Keeps the Android wake lock in step with "a run is active".
///
/// The native side acquires on true and releases on false, and caps one
/// acquire at 20 minutes. So while work runs we re-send true every
/// [heartbeat] (10 minutes): without the heartbeat a long turn loses the lock
/// halfway through and the phone sleeps mid-run, which is the one thing the
/// on-device harness cannot survive. When nothing runs there is no timer and
/// no lock.
class RunActiveKeeper {
  RunActiveKeeper({
    required this.channel,
    this.heartbeat = const Duration(minutes: 10),
  });

  final ReevRuntimeChannel channel;
  final Duration heartbeat;

  bool _active = false;
  Timer? _timer;

  /// How many times the channel was told something. Test/diagnostic only.
  int sends = 0;

  bool get active => _active;

  /// True while the heartbeat is armed.
  bool get heartbeating => _timer != null;

  /// Driven by the busy signal ("any session running or awaiting input").
  /// Repeating the current value is free: it neither re-sends nor re-arms.
  Future<void> setBusy(bool busy) async {
    if (busy == _active) return;
    _active = busy;
    _timer?.cancel();
    _timer = null;
    await _send(busy);
    if (busy) {
      _timer = Timer.periodic(heartbeat, (_) => unawaited(_send(true)));
    }
  }

  Future<void> _send(bool on) async {
    sends++;
    await channel.setRunActive(on);
  }

  void dispose() {
    _timer?.cancel();
    _timer = null;
  }
}

/// The busy signal as the keeper sees it: tolerant of a sessions index that
/// cannot be built (tests, desktop, or a window before a workspace exists).
/// Unknown reads as "nothing running", which can only ever cost the wake lock
/// - never the run - so it is the safe direction to fail in.
final runActiveBusyProvider = Provider<bool>((ref) {
  try {
    return ref.watch(appBusyProvider);
  } catch (_) {
    return false;
  }
});

/// One keeper for the app, driven by [appBusyProvider]. Watch it from the
/// shell so it lives as long as the app does; the listener does the work.
final runActiveKeeperProvider = Provider<RunActiveKeeper>((ref) {
  final keeper = RunActiveKeeper(channel: ref.watch(reevRuntimeChannelProvider));
  ref.onDispose(keeper.dispose);
  ref.listen<bool>(runActiveBusyProvider, (_, busy) {
    unawaited(keeper.setBusy(busy));
  }, fireImmediately: true);
  return keeper;
});
