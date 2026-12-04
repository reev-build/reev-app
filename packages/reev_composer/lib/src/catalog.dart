import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

class ProviderOption {
  const ProviderOption(this.id, this.label);
  final String id, label;
}

class ModelOption {
  const ModelOption(this.providerId, this.id, this.label,
      {this.thoughtLevels = const [], this.thoughtValues = const [], this.defaultThought, this.synthesized = false});
  final String providerId, id, label;

  /// True for entries synthesized from `settings.model.current`
  /// (catalogWithCurrent): shown in the picker so the active model is
  /// truthful, but not evidence the model still exists in the registry.
  final bool synthesized;

  /// Wire values parallel to [thoughtLevels] (labels); empty when the catalog
  /// has no separate values. [defaultThought] is the model's default level value.
  final List<String> thoughtValues;
  final String? defaultThought;

  /// Level names low to high; empty = model has no thought control.
  final List<String> thoughtLevels;
}

class ModelCatalog {
  const ModelCatalog(this.providers, this.models);
  final List<ProviderOption> providers;
  final List<ModelOption> models;
  List<ModelOption> modelsOf(String providerId) => [for (final m in models) if (m.providerId == providerId) m];
}

/// Supplied by the app (from provider registry / config options). Empty by
/// default: the live catalog comes from the session snapshot (see
/// [sessionModelCatalogProvider]).
final modelCatalogProvider = Provider<ModelCatalog>((ref) => const ModelCatalog([], []));

/// Live catalog from `snapshot.settings.model.available[]` (hub dynamic
/// catalog; re-read on every snapshot, so a new sign-in or API key shows on the
/// next snapshot). Returns null when the snapshot carries no model settings.
/// Entries: {ref:{providerId,modelId}, label, providerLabel,
/// reasoning?:{levels:[{value,label}], defaultLevel}}.
ModelCatalog? catalogFromSettings(Object? settings) {
  if (settings is! Map) return null;
  final model = settings['model'];
  if (model is! Map) return null;
  final avail = model['available'];
  if (avail is! List) return null;
  final providers = <ProviderOption>[];
  final models = <ModelOption>[];
  for (final e in avail) {
    if (e is! Map) continue;
    final ref = e['ref'];
    if (ref is! Map) continue;
    final pid = '${ref['providerId'] ?? ''}';
    final mid = '${ref['modelId'] ?? ''}';
    if (pid.isEmpty || mid.isEmpty) continue;
    if (!providers.any((p) => p.id == pid)) {
      final pl = '${e['providerLabel'] ?? ''}';
      providers.add(ProviderOption(pid, pl.isEmpty ? pid : pl));
    }
    final reasoning = e['reasoning'];
    final levels = reasoning is Map && reasoning['levels'] is List
        ? [for (final l in reasoning['levels'] as List) if (l is Map) l]
        : const <Map>[];
    final label = '${e['label'] ?? ''}';
    models.add(ModelOption(pid, mid, label.isEmpty ? mid : label,
        thoughtLevels: [for (final l in levels) '${l['label'] ?? l['value']}'],
        thoughtValues: [for (final l in levels) '${l['value'] ?? ''}'],
        defaultThought:
            reasoning is Map ? reasoning['defaultLevel'] as String? : null));
  }
  return ModelCatalog(providers, models);
}

/// The saved-selection map (`{providerId, modelId, thought}`) for the
/// snapshot's `settings.model.current` / `settings.thoughtLevel.current`, or
/// null. Used when the draft has no explicit pick yet.
Map<String, dynamic>? currentSelectionFromSettings(Object? settings, ModelCatalog c) {
  if (settings is! Map) return null;
  final cur = (settings['model'] is Map ? settings['model']['current'] : null);
  if (cur is! Map) return null;
  final ref = cur['ref'] is Map ? cur['ref'] as Map : cur;
  final pid = '${ref['providerId'] ?? ''}';
  final mid = '${ref['modelId'] ?? ''}';
  final m = c.models.where((m) => m.providerId == pid && m.id == mid).firstOrNull;
  if (m == null) return null;
  final tl = settings['thoughtLevel'];
  final tv = tl is Map ? tl['current'] : null;
  final i = tv == null ? -1 : m.thoughtValues.indexOf('$tv');
  return {
    'providerId': pid,
    'modelId': mid,
    if (i >= 0) 'thought': i,
    if (i < 0 && m.defaultThought != null && m.thoughtValues.contains(m.defaultThought))
      'thought': m.thoughtValues.indexOf(m.defaultThought!),
  };
}

/// True when the session's saved model is no longer in the catalog (it was
/// removed in model settings): the picker then asks for another one.
bool currentModelMissing(Object? settings, ModelCatalog c) {
  if (settings is! Map) return false;
  final cur = settings['model'] is Map ? settings['model']['current'] : null;
  if (cur is! Map) return false;
  final ref = cur['ref'] is Map ? cur['ref'] as Map : cur;
  final pid = '${ref['providerId'] ?? ''}';
  final mid = '${ref['modelId'] ?? ''}';
  if (mid.isEmpty) return false;
  // Synthesized current entries don't count: missing means missing from the
  // registry/session catalog, not from the picker's display row.
  return !c.models
      .any((m) => !m.synthesized && m.providerId == pid && m.id == mid);
}

/// App-provided catalog when set, otherwise the session snapshot's. The app
/// overrides [modelCatalogProvider] with the provider-registry view
/// (host/model-selection/getView), like the original's Host
/// ModelSelectionView; the session snapshot then only enriches thought levels
/// and guarantees the current model is present
/// (ensureSelectOptionCurrentValue in the original).
final sessionModelCatalogProvider =
    Provider.autoDispose.family<ModelCatalog, String?>((ref, sessionId) {
  final base = ref.watch(modelCatalogProvider);
  if (sessionId == null) return base;
  final snap = ref.watch(conversationProvider(sessionId).select((s) => s.snapshot));
  final settings = snap?.rest['settings'];
  final merged = base.providers.isNotEmpty
      ? mergeThoughtLevels(base, settings)
      : (catalogFromSettings(settings) ?? base);
  return catalogWithCurrent(merged, settings);
});

/// Fills thought levels on [base] models from `settings.model.available[]`
/// entries that match provider+model; unmatched entries are ignored (the
/// registry is the model source of truth, session settings only know
/// reasoning metadata).
ModelCatalog mergeThoughtLevels(ModelCatalog base, Object? settings) {
  final fromSettings = catalogFromSettings(settings);
  if (fromSettings == null) return base;
  ModelOption? match(ModelOption m) {
    for (final s in fromSettings.models) {
      if (s.providerId == m.providerId && s.id == m.id) return s;
    }
    return null;
  }

  var changed = false;
  final models = [
    for (final m in base.models)
      () {
        final s = match(m);
        if (s == null ||
            (s.thoughtLevels.isEmpty && s.thoughtValues.isEmpty)) {
          return m;
        }
        changed = true;
        return ModelOption(m.providerId, m.id, m.label,
            thoughtLevels: s.thoughtLevels,
            thoughtValues: s.thoughtValues,
            defaultThought: s.defaultThought);
      }(),
  ];
  return changed ? ModelCatalog(base.providers, models) : base;
}

/// Guarantees the session's current model appears in the catalog (the
/// original's ensureSelectOptionCurrentValue): when `settings.model.current`
/// names a provider/model missing from [c], a minimal entry is synthesized so
/// the picker shows the true active model instead of falling back to the
/// first one.
ModelCatalog catalogWithCurrent(ModelCatalog c, Object? settings) {
  if (settings is! Map) return c;
  final model = settings['model'];
  if (model is! Map) return c;
  final cur = model['current'];
  if (cur is! Map) return c;
  final ref = cur['ref'] is Map ? cur['ref'] as Map : cur;
  final pid = '${ref['providerId'] ?? ''}';
  final mid = '${ref['modelId'] ?? ''}';
  if (pid.isEmpty || mid.isEmpty) return c;
  if (c.models.any((m) => m.providerId == pid && m.id == mid)) return c;
  final providers = [...c.providers];
  if (!providers.any((p) => p.id == pid)) {
    final pl = '${cur['providerLabel'] ?? ''}';
    providers.add(ProviderOption(pid, pl.isEmpty ? pid : pl));
  }
  final label = '${cur['label'] ?? ''}';
  return ModelCatalog(providers, [
    ...c.models,
    ModelOption(pid, mid, label.isEmpty ? mid : label, synthesized: true),
  ]);
}

/// A saved model selection that is still real: the same shape the draft and
/// the send request use (`{providerId, modelId, thought}`), or null when the
/// catalog no longer has that model. A dead pick - a model removed from the
/// account, like `gpt-5-codex` under a ChatGPT plan - must never be shown as
/// selected and never travel to the engine, which answers it with a 400.
Map<String, dynamic>? validModelSelection(Object? sel, ModelCatalog c) {
  if (sel is! Map) return null;
  final pid = '${sel['providerId'] ?? ''}';
  final mid = '${sel['modelId'] ?? ''}';
  if (pid.isEmpty || mid.isEmpty) return null;
  final exists = c.models.any((m) => m.providerId == pid && m.id == mid);
  return exists ? sel.cast<String, dynamic>() : null;
}

/// Commits a pick on a session: command `switchModelConfig`
/// {provider, model, thought}; thought is the level value, or "" to keep.
Future<bool> commitModelConfig(WidgetRef ref, String sessionId, ModelOption m,
    {int? thoughtIndex}) async {
  final t = ref.read(conversationTransportProvider);
  if (t is! ReevWsConversationTransport) return false;
  final thought = thoughtIndex != null &&
          thoughtIndex >= 0 &&
          thoughtIndex < m.thoughtValues.length
      ? m.thoughtValues[thoughtIndex]
      : '';
  try {
    final ack = await t.sendCommand(
      type: 'switchModelConfig',
      sessionId: sessionId,
      payload: {'provider': m.providerId, 'model': m.id, 'thought': thought},
      commandId: newCommandId(),
    );
    return ack.isAdmitted || ack.status == 'noop';
  } catch (_) {
    return false;
  }
}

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
