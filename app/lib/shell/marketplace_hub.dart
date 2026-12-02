import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'host_services.dart';

class InstalledPlugin {
  const InstalledPlugin(this.name, this.marketplace, this.enabled);
  final String name, marketplace;
  final bool enabled;
}

/// Installed plugins from `host/plugins/getOverview` (read-only on the hub:
/// there is no marketplace catalog or installer channel yet). Null = no hub.
final installedPluginsProvider = FutureProvider<List<InstalledPlugin>?>((
  ref,
) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  final r = await rpc('host/plugins/getOverview', {});
  final rows = r is Map && r['plugins'] is List ? r['plugins'] as List : const [];
  return [
    for (final e in rows)
      if (e is Map)
        InstalledPlugin(
          '${e['name'] ?? ''}',
          '${e['marketplace'] ?? ''}',
          e['enabled'] == true,
        ),
  ];
});

/// The hub has no scheduler channel yet: the list is honestly empty and
/// edits are refused instead of being silently dropped.
class HubAutomationsSource implements AutomationsSource {
  @override
  Future<AutomationsData> load() async => const AutomationsData();
  Never _no() => throw StateError('scheduler unavailable');
  @override
  Future<void> save(Automation a) async => _no();
  @override
  Future<void> setEnabled(String id, bool enabled) async => _no();
  @override
  Future<void> markRead(String inboxId) async {}
  @override
  Future<void> decide(String inboxId, {required bool approve}) async => _no();
}
