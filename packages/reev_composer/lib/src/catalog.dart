import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

class ProviderOption {
  const ProviderOption(this.id, this.label);
  final String id, label;
}

class ModelOption {
  const ModelOption(this.providerId, this.id, this.label, {this.thoughtLevels = const []});
  final String providerId, id, label;

  /// Level names low to high; empty = model has no thought control.
  final List<String> thoughtLevels;
}

class ModelCatalog {
  const ModelCatalog(this.providers, this.models);
  final List<ProviderOption> providers;
  final List<ModelOption> models;
  List<ModelOption> modelsOf(String providerId) => [for (final m in models) if (m.providerId == providerId) m];
}

/// Supplied by the app (from provider registry / config options).
final modelCatalogProvider = Provider<ModelCatalog>((ref) => const ModelCatalog([], []));

class ToolbarSelection {
  const ToolbarSelection(this.providerId, this.modelId, this.thoughtIndex);
  final String providerId, modelId;
  final int thoughtIndex;
}

/// Resolves the effective selection from the persisted draft
/// (`modelSelection: {providerId, modelId, thought}`), falling back to the
/// first valid provider/model, and clamping thought to the model's levels.
ToolbarSelection? resolveSelection(ModelCatalog c, Map<String, dynamic>? saved) {
  if (c.providers.isEmpty) return null;
  final pid = c.providers.any((p) => p.id == saved?['providerId'])
      ? saved!['providerId'] as String
      : c.providers.first.id;
  final models = c.modelsOf(pid);
  if (models.isEmpty) return null;
  final m = models.firstWhere((m) => m.id == saved?['modelId'], orElse: () => models.first);
  final raw = saved?['thought'];
  final t = raw is int ? raw : (m.thoughtLevels.length - 1).clamp(0, 1 << 20);
  final clamped = m.thoughtLevels.isEmpty ? 0 : t.clamp(0, m.thoughtLevels.length - 1);
  return ToolbarSelection(pid, m.id, clamped);
}

extension ComposerSelectionWrite on ComposerDraftNotifier {
  void selectProvider(ModelCatalog c, String providerId) {
    final models = c.modelsOf(providerId);
    if (models.isEmpty) return;
    _write(providerId, models.first);
  }

  void selectModel(ModelCatalog c, ModelOption m) => _write(m.providerId, m);

  void selectThought(ToolbarSelection s, int i) => update((d) => d.copyWith(modelSelection: {
        ...?d.modelSelection,
        'providerId': s.providerId,
        'modelId': s.modelId,
        'thought': i,
      }));

  void _write(String pid, ModelOption m) => update((d) {
        final old = d.modelSelection?['thought'];
        final t = m.thoughtLevels.isEmpty
            ? 0
            : (old is int ? old : m.thoughtLevels.length - 1).clamp(0, m.thoughtLevels.length - 1);
        return d.copyWith(modelSelection: {'providerId': pid, 'modelId': m.id, 'thought': t});
      });
}
