import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' as rs;

import 'host_services.dart';
import 'db_profile_hub.dart';
import 'host_terminal.dart'
    show hostConnectionStatesProvider, hostEventsProvider;
import 'model_registry_hub.dart';
import 'provider_hub.dart';

/// Hub settings-family change events (BE): the hub pushes
/// `host/event {channel, event:'onDidChange', data:<full view>}` on the
/// `provider-settings` and `model-selection` channels after
/// `host/_subscribe {channels:[...]}`. Subscriptions drop on disconnect, so
/// re-subscribe on every return to ready. Either event refreshes both the
/// providers list and the composer registry catalog (the registry view is
/// derived from the same provider config).
final settingsViewWatcherProvider = Provider<void>((ref) {
  final rpc = ref.watch(hostRpcProvider);
  final events = ref.watch(hostEventsProvider);
  if (rpc == null || events == null) return;

  const channels = ['provider-settings', 'model-selection', 'db-profile'];
  var subscribed = false;

  Future<void> subscribe() async {
    try {
      await rpc('host/_subscribe', {'channels': channels});
      subscribed = true;
    } catch (_) {
      // Hub without these channels (older overlay): getView polling on
      // invalidation still works; the next ready transition retries.
    }
  }

  final subs = <StreamSubscription<dynamic>>[
    events.listen((e) {
      if (e.name != 'host/event' || e.payload is! Map) return;
      final p = (e.payload! as Map).cast<String, dynamic>();
      if (p['event'] != 'onDidChange') return;
      final ch = p['channel'];
      if (ch == 'provider-settings') {
        ref.invalidate(providersListProvider);
        ref.invalidate(registryModelCatalogProvider);
      } else if (ch == 'db-profile') {
        ref.invalidate(dbProfileProvider);
      } else if (ch == 'model-selection') {
        ref.invalidate(registryModelCatalogProvider);
      }
    }),
  ];
  final states = ref.watch(hostConnectionStatesProvider);
  if (states != null) {
    subs.add(states.listen((s) {
      if (s == rs.ReevConnectionState.ready) unawaited(subscribe());
    }));
  }
  unawaited(subscribe());

  ref.onDispose(() {
    for (final s in subs) {
      unawaited(s.cancel());
    }
    if (subscribed) {
      unawaited(rpc('host/_unsubscribe', {'channels': channels})
          .catchError((_) => null));
    }
  });
});
