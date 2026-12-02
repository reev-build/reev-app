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
      models.add(ModelOption(pid, mid, label.isEmpty ? mid : label));
    }
  }
  if (providers.isEmpty) return null;
  return ModelCatalog(providers, models);
}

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
