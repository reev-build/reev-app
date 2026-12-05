import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';

import 'host_services.dart';

/// Provider-registry model catalog (hub `model-selection` channel, settings
/// family, so `{args:[]}`). This is the composer model picker's source of
/// truth, like the original's Host ModelSelectionView (V4ComposerToolbar
/// builds its menu from it, not from session settings); the session snapshot
/// only adds thought levels and the current-model guarantee on top.
Future<ModelCatalog?> _fetch(HostRpc rpc) async {
  final r = await rpc('host/model-selection/getView', {'args': []});
  if (r is! Map) return null;
  final rows = r['providers'] is List ? r['providers'] as List : const [];
  final providers = <ProviderOption>[];
  final models = <ModelOption>[];
  for (final e in rows) {
    if (e is! Map) continue;
    final pid = '${e['providerId'] ?? ''}';
    if (pid.isEmpty) continue;
    final name = '${e['providerName'] ?? e['templateId'] ?? ''}';
    providers.add(ProviderOption(pid, name.isEmpty ? pid : name));
    final ms = e['models'] is List ? e['models'] as List : const [];
    for (final m in ms) {
      if (m is! Map) continue;
      final mid = '${m['modelId'] ?? ''}';
      if (mid.isEmpty) continue;
      // Display names live in the model rule config (`displayName`), same as
      // provider-settings getView.
      final cfg = m['config'] is Map ? m['config'] as Map : const {};
      final label = '${cfg['displayName'] ?? ''}';
      // Reasoning levels live at config.optionSpecs.reasoningLevel.values
      // (plain wire ids, no labels). This view is the live one: the session
      // snapshot's settings only carry levels after the session is rebuilt,
      // which is why a level saved in the model editor used to need a restart
      // before the composer offered it (device, 48bd2be).
      final specs = cfg['optionSpecs'];
      final rl = specs is Map ? specs['reasoningLevel'] : null;
      final rawVals = rl is Map && rl['values'] is List
          ? rl['values'] as List
          : const [];
      final vals = [
        for (final v in rawVals)
          if (v is String && v.isNotEmpty) v,
      ];
      // Optional sibling `map`: "low=minimal,..." (wire value -> display).
      final rawMap = rl is Map ? rl['map'] : null;
      final shown = <String, String>{};
      if (rawMap is String) {
        for (final part in rawMap.split(RegExp(r'[,;\n]'))) {
          final i = part.indexOf('=');
          if (i > 0) {
            final k = part.substring(0, i).trim(), v = part.substring(i + 1).trim();
            if (k.isNotEmpty && v.isNotEmpty) shown[k] = v;
          }
        }
      }
      models.add(ModelOption(pid, mid, label.isEmpty ? mid : label,
          thoughtValues: vals,
          thoughtLevels: [for (final v in vals) shown[v] ?? v]));
    }
  }
  if (providers.isEmpty) return null;
  return ModelCatalog(providers, models);
}

/// Last registry catalog that actually carried providers.
final _lastGoodModelCatalogProvider =
    StateProvider<ModelCatalog>((ref) => const ModelCatalog([], []));

/// The registry catalog, holding its last non-empty value when the live one is
/// missing: a fetch in flight, a failed fetch or a hub that is not up yet must
/// not blank the composer's model pill.
final lastGoodModelCatalogProvider = Provider<ModelCatalog>((ref) {
  ref.listen(registryModelCatalogProvider, (_, next) {
    final catalog = next.valueOrNull;
    if (catalog != null && catalog.providers.isNotEmpty) {
      ref.read(_lastGoodModelCatalogProvider.notifier).state = catalog;
    }
  });
  final live = ref.watch(registryModelCatalogProvider).valueOrNull;
  if (live != null && live.providers.isNotEmpty) return live;
  return ref.watch(_lastGoodModelCatalogProvider);
});

/// Live registry catalog; null until the hub answers (or on failure, where
/// the session-settings catalog remains the fallback).
final registryModelCatalogProvider = FutureProvider<ModelCatalog?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  if (rpc == null) return null;
  try {
    return await _fetch(rpc);
  } catch (_) {
    return null;
  }
});
