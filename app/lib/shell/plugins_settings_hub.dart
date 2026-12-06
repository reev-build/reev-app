import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';
import '../screens/active_composer_base.dart';

/// Live installed plugins for the settings Plugins tab: plugins/overview
/// (PluginsSvc in reevex) is the catalog of record. The page used to
/// render fixture placeholders because nothing in app/ fed
/// controller.plugins. The overview works without a workspace.
///
/// Only the installedPlugins side is mapped here; availablePlugins and
/// marketplaces feed the marketplace store page, which is not built yet.
/// The full plugins/overview payload, fetched once and split by the
/// providers below: installedPlugins feed the management list,
/// availablePlugins and marketplaces feed the store page.
final pluginsOverviewProvider = FutureProvider<Map>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return const {};
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  final res = await rpc('host/plugins/getOverview', {
    if (ws != null) 'workspacePath': ws.path,
  });
  return res is Map ? res : const {};
});

final pluginsListProvider = FutureProvider<List<PluginItem>?>((ref) async {
  final m = await ref.watch(pluginsOverviewProvider.future);
  final rows = m['installedPlugins'] is List
      ? m['installedPlugins'] as List
      : const [];
  // Shared mapping (reev_settings): the page's tests drive real overview
  // payload shapes through this exact function.
  return [
    for (final e in rows)
      if (e is Map) pluginItemFromOverview(e),
  ];
});

/// plugins/overview `diagnostics`, mapped for the detail's warnings section.
/// Same cached overview future as the lists, so this costs no extra round trip.
final pluginDiagnosticsProvider =
    FutureProvider<List<PluginDiagnosticItem>>((ref) async {
  final m = await ref.watch(pluginsOverviewProvider.future);
  final rows = m['diagnostics'] is List
      ? m['diagnostics'] as List
      : const [];
  return pluginDiagnosticsFromOverview(rows);
});

/// Store page: catalog entries and marketplace sources.
final storePluginsListProvider =
    FutureProvider<List<StorePluginItem>>((ref) async {
  final m = await ref.watch(pluginsOverviewProvider.future);
  final rows = m['availablePlugins'] is List
      ? m['availablePlugins'] as List
      : const [];
  return [
    for (final e in rows)
      if (e is Map) storePluginItemFromOverview(e),
  ];
});

final pluginMarketplacesProvider =
    FutureProvider<List<PluginMarketplaceItem>>((ref) async {
  final m = await ref.watch(pluginsOverviewProvider.future);
  final rows = m['marketplaces'] is List ? m['marketplaces'] as List : const [];
  return [
    for (final e in rows)
      if (e is Map) marketplaceFromOverview(e),
  ];
});

/// plugins/installPlugin: full staged install from a marketplace
/// (marketplace-relative or staged source), scope user. Returns an error
/// text or null on success.
Future<String?> installPlugin(WidgetRef ref, StorePluginItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/plugins/installPlugin', {
      if (ws != null) 'workspacePath': ws.path,
      'pluginName': item.name,
      'marketplace': item.marketplace,
      'scope': 'user',
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// plugins/marketplace add / remove / update. Add accepts a GitHub repo,
/// git URL, .json URL, file or directory path (backend parse_source).
Future<String?> addPluginMarketplace(WidgetRef ref, String source) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  if (source.isEmpty) return 'source is empty';
  try {
    await rpc('host/plugins/addPluginMarketplace', {'source': source});
    return null;
  } catch (e) {
    return '$e';
  }
}

Future<String?> removePluginMarketplace(
    WidgetRef ref, PluginMarketplaceItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  try {
    await rpc('host/plugins/removePluginMarketplace', {
      'marketplace': item.id,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

Future<String?> refreshPluginMarketplace(
    WidgetRef ref, PluginMarketplaceItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  try {
    await rpc('host/plugins/updatePluginMarketplace', {
      'marketplace': item.id,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Enable/disable one installed plugin (plugins/setPluginEnabled).
/// Returns the host's reason on failure and null on success, the same contract
/// uninstallPlugin and updatePlugin already have: the row puts its switch back
/// and shows the reason, which a bool could not carry.
Future<String?> setPluginEnabled(
  WidgetRef ref,
  PluginItem item,
  bool enabled,
) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/plugins/setPluginEnabled', {
      if (ws != null) 'workspacePath': ws.path,
      'pluginId': item.id ?? item.name,
      'enabled': enabled,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

/// Component groups of one installed plugin (host/plugins/describePlugin ->
/// plugins/describe): the card's data. Read on tap, never on the overview path, and the answer is
/// cached by the section per plugin id. The payload's `componentGroups` is {kind, count,
/// items:[{name, description}]}; a kind the plugin does not ship is absent from it.
Future<List<PluginComponentGroup>> describePluginComponents(
    WidgetRef ref, String pluginId) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) throw 'host unavailable';
  final res = await rpc('host/plugins/describePlugin', {'pluginId': pluginId});
  final m = res is Map ? res : const {};
  return pluginComponentGroupsFromDescribe(m['componentGroups']);
}

/// Uninstall (plugins/uninstallPlugin) / update (plugins/updatePlugin);
/// return an error text or null on success.
Future<String?> uninstallPlugin(WidgetRef ref, PluginItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/plugins/uninstallPlugin', {
      if (ws != null) 'workspacePath': ws.path,
      'pluginId': item.id ?? item.name,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}

Future<String?> updatePlugin(WidgetRef ref, PluginItem item) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return 'host unavailable';
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/plugins/updatePlugin', {
      if (ws != null) 'workspacePath': ws.path,
      'pluginId': item.id ?? item.name,
    });
    return null;
  } catch (e) {
    return '$e';
  }
}
