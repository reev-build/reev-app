import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';
import '../screens/conversation_screen.dart' show activeComposerBaseProvider;

/// Live installed plugins for the settings Plugins tab: plugins/overview
/// (PluginsSvc in reevex) is the catalog of record. The page used to
/// render fixture placeholders because nothing in app/ fed
/// controller.plugins. The overview works without a workspace.
///
/// Only the installedPlugins side is mapped here; availablePlugins and
/// marketplaces feed the marketplace store page, which is not built yet.
final pluginsListProvider = FutureProvider<List<PluginItem>?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  final res = await rpc('host/plugins/getOverview', {
    if (ws != null) 'workspacePath': ws.path,
  });
  final m = res is Map ? res : const {};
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

/// Enable/disable one installed plugin (plugins/setPluginEnabled).
/// Returns false on failure so the caller can reload.
Future<bool> setPluginEnabled(
  WidgetRef ref,
  PluginItem item,
  bool enabled,
) async {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return false;
  final ws = ref.read(activeComposerBaseProvider)?.workspace;
  try {
    await rpc('host/plugins/setPluginEnabled', {
      if (ws != null) 'workspacePath': ws.path,
      'pluginId': item.id ?? item.name,
      'enabled': enabled,
    });
    return true;
  } catch (_) {
    return false;
  }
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
