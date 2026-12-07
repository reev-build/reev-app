import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_l10n/reev_l10n.dart';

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

/// The word a reasoning level is shown as.
///
/// Reference: chat-input-toolbar/thoughtLevelLabels.ts maps a wire level
/// through the shared word table (off/on/minimal/low/medium/high/xhigh/max/
/// ultra) and shows the provider's own name only when the table has no entry
/// for it. Every surface that names a level calls this - the picker's effort
/// row and the composer's effort pill - so the same level never appears in two
/// spellings. The catalog's own label is the level id, which is why the word is
/// resolved here rather than printed. [fallback] is the provider's name, never
/// blank.
String thoughtLevelWord(ReevL10n? l, String value, String fallback) {
  if (l == null) return fallback;
  switch (value.trim().toLowerCase()) {
    case 'disabled':
    case 'false':
    case 'no':
    case 'none':
    case 'nothink':
    case 'no-think':
    case 'no_think':
    case 'off':
      return l.chatToolbarThoughtLevelValueOff;
    case 'enable':
    case 'enabled':
    case 'on':
    case 'true':
      return l.chatToolbarThoughtLevelValueOn;
    case 'minimal':
      return l.chatToolbarThoughtLevelValueMinimal;
    case 'low':
      return l.chatToolbarThoughtLevelValueLow;
    case 'medium':
      return l.chatToolbarThoughtLevelValueMedium;
    case 'high':
      return l.chatToolbarThoughtLevelValueHigh;
    case 'extra-high':
    case 'extra_high':
    case 'xhigh':
      return l.chatToolbarThoughtLevelValueXhigh;
    case 'max':
      return l.chatToolbarThoughtLevelValueMax;
    case 'ultra':
      return l.chatToolbarThoughtLevelValueUltra;
    default:
      return fallback;
  }
}

/// `providerId|modelId` of the session's saved model, or null when the
/// settings have not arrived or name no model. Cheap key for noticing the
/// session moving underneath a pick the draft is holding.
String? sessionModelKey(Object? settings) {
  if (settings is! Map) return null;
  final model = settings['model'];
  if (model is! Map) return null;
  final cur = model['current'];
  if (cur is! Map) return null;
  final rf = cur['ref'] is Map ? cur['ref'] as Map : cur;
  final pid = '${rf['providerId'] ?? ''}';
  final mid = '${rf['modelId'] ?? ''}';
  if (pid.isEmpty || mid.isEmpty) return null;
  return '$pid|$mid';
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

/// Why this selection cannot be submitted yet, or null when it can. Reference
/// createComposerSubmissionConfig (composerSubmissionConfig.ts:32-33 @82a618d4) returns
/// null - no submission - when validateModelSelectionOptions fails, which
/// includes a reasoning level that is empty or not one of the model's values.
/// A selection that is absent entirely is not an issue here: the send then
/// carries no selection and the session's own config applies.
String? modelSelectionIssue(ModelCatalog c, Object? sel) {
  final s = validModelSelection(sel, c);
  if (s == null) return null;
  final m = c.models.firstWhere(
      (m) => m.providerId == s['providerId'] && m.id == s['modelId']);
  if (m.thoughtValues.isEmpty) return null;
  final t = s['thought'];
  return t is int && t >= 0 && t < m.thoughtValues.length ? null : 'noThought';
}

/// The `switchModelConfig` payload. The engine reads the level with as_str
/// only (thoughtLevel): an int index is dropped to "no level", and TL1 then
/// hard-fails the turn - so the level travels as its own STRING value. A model
/// with no declared levels omits `thought` entirely.
Map<String, dynamic> wireSwitchModelConfig(ModelOption m, int? thoughtIndex) {
  final level = thoughtIndex != null &&
          thoughtIndex >= 0 &&
          thoughtIndex < m.thoughtValues.length
      ? m.thoughtValues[thoughtIndex]
      : null;
  return {
    'provider': m.providerId,
    'model': m.id,
    if (level != null) 'thought': level,
  };
}

/// The selection a send carries: {providerId, modelId, options.reasoningLevel}
/// with the level as its STRING value, never the index. A model with no levels
/// carries no options at all.
Map<String, dynamic>? wireModelSelection(Object? sel, ModelCatalog c) {
  final s = validModelSelection(sel, c);
  if (s == null) return null;
  final m = c.models.firstWhere(
      (m) => m.providerId == s['providerId'] && m.id == s['modelId']);
  final t = s['thought'];
  final level = t is int && t >= 0 && t < m.thoughtValues.length
      ? m.thoughtValues[t]
      : null;
  return {
    'providerId': m.providerId,
    'modelId': m.id,
    if (level != null) 'options': {'reasoningLevel': level},
  };
}

/// Commits a pick on a session: command `switchModelConfig`
/// {provider, model, thought}; thought is the level value, or "" to keep.
///
/// [baseRevision] is the projection revision the composer rendered against
/// (the snapshot it already read), never a fresh read at commit time.
/// `switchModelConfig` is a CAS command, so a null revision is
/// [CommitOutcome.unavailable] instead of the ArgumentError the transport
/// would throw.
///
/// A `stale` ack is not a refusal: the host rejected the revision, not the
/// pick. The revision moves on every streaming frame, so a session that has
/// seen any activity answers stale to a perfectly good switch - and treating
/// that as a rejection put the pill back and silently ate the tap. The pick is
/// re-sent once at the revision the host decided at
/// ([CommandAckResult.revisionAtDecision]); a real refusal, or a second stale,
/// ends it. A refusal comes back with the host's own reasonCode and message, so
/// the composer can say why the pick went back instead of only undoing it.
Future<ModelCommit> commitModelConfig(WidgetRef ref, String sessionId,
    ModelOption m, {int? thoughtIndex, int? baseRevision}) async {
  final t = ref.read(conversationTransportProvider);
  // Capability, not concrete class: any transport that can send commands
  // commits a pick. The WS transport and the test fake both declare
  // [CommandTransport]; anything else has no session to write to.
  if (t is! CommandTransport) return const ModelCommit(CommitOutcome.unavailable);
  if (baseRevision == null) return const ModelCommit(CommitOutcome.unavailable);
  // CommandTransport is unrelated to ConversationTransport, so the type test
  // above does not promote t; the cast is what makes sendCommand visible.
  final ct = t as CommandTransport;
  final payload = wireSwitchModelConfig(m, thoughtIndex);
  Future<CommandAckResult> send(int revision) => ct.sendCommand(
        type: 'switchModelConfig',
        sessionId: sessionId,
        payload: payload,
        commandId: newCommandId(),
        baseRevision: revision,
      );
  try {
    final first = await send(baseRevision);
    if (first.isAdmitted || first.status == 'noop') {
      return const ModelCommit(CommitOutcome.committed);
    }
    if (first.needsRefresh) {
      final second = await send(first.revisionAtDecision);
      if (second.isAdmitted || second.status == 'noop') {
        return const ModelCommit(CommitOutcome.committed);
      }
      // A second stale is still not a refusal: the session keeps moving.
      if (second.needsRefresh) return const ModelCommit(CommitOutcome.unavailable);
      return ModelCommit.of(CommitOutcome.rejected, second);
    }
    return ModelCommit.of(CommitOutcome.rejected, first);
  } catch (_) {
    // Unsettled, not refused: the host may still apply it, and the next send
    // carries the draft's selection anyway.
    return const ModelCommit(CommitOutcome.unavailable);
  }
}

class ToolbarSelection {
  const ToolbarSelection(this.providerId, this.modelId, this.thoughtIndex);
  final String providerId, modelId;

  /// Index into the model's levels, or null when no level is chosen yet
  /// (reference modelThoughtOption.ts currentValue "" - reasoning has no
  /// default of its own).
  final int? thoughtIndex;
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
  // Reference (packages/ui/src/lib/modelThoughtOption.ts:26-30 @82a618d4, the
  // level written inline in the option builder): an existing selection never
  // invents a level. A saved level that is not one of the model's values clears
  // to "no level" and the model stays. Only a composer with no saved selection
  // at all starts at the highest level - the same default an explicit pick gets
  // (completeNewModelSelection values.at(-1)).
  final int? level = m.thoughtLevels.isEmpty
      ? null
      : raw is int && raw >= 0 && raw < m.thoughtLevels.length
          ? raw
          : saved == null
              ? m.thoughtLevels.length - 1
              : null;
  return ToolbarSelection(pid, m.id, level);
}

/// What a pick's `switchModelConfig` did on the host.
///
/// Three outcomes, not two: [unavailable] is not a failure. Before the first
/// snapshot arrives there is no revision to send, so the commit cannot go out
/// yet - and a transport failure leaves the command unsettled, not refused. In
/// both cases the user's tap was never rejected, so the optimistic pick stays
/// in the draft. Only [rejected] puts the pill back, because only then does the
/// session really hold something else.
enum CommitOutcome {
  /// Admitted, or a no-op the host already had.
  committed,
  /// The host refused it: the draft goes back to what it held.
  rejected,
  /// Nothing to commit against yet. The pick stays.
  unavailable,
}

/// What a pick's `switchModelConfig` did, and - when the host refused it - the
/// host's own reason.
///
/// The reason travels with the outcome because the composer shows it: a pill
/// that goes back in silence reads as a tap that never registered, which is
/// indistinguishable from a broken app. [reasonCode] and [message] are the
/// ack's fields verbatim; nothing here invents a reason, and a host that sends
/// none gets no parenthesis.
class ModelCommit {
  const ModelCommit(this.outcome, {this.reasonCode, this.message});

  /// A refusal, carrying whatever the host said about it.
  ModelCommit.of(CommitOutcome outcome, CommandAckResult ack)
      : this(outcome, reasonCode: ack.reasonCode, message: ack.message);

  final CommitOutcome outcome;
  final String? reasonCode, message;

  bool get rejected => outcome == CommitOutcome.rejected;
}

/// Put the draft back exactly as it was before a pick that could not be
/// committed: the pill must show what the draft held, not the level the user
/// just tapped. Silence plus a truthful pill beats an error toast per failed
/// tap.
///
/// [before] is the draft's `modelSelection` captured before the optimistic
/// write. When the draft had none, the model stays and the level is cleared: an
/// existing selection never invents a level (modelThoughtOption.ts:26-30 @82a618d4),
/// so the empty control asks for one instead of jumping to the
/// highest.
extension ComposerSelectionRevert on ComposerDraftNotifier {
  void revertToSession(ModelCatalog c, Map<String, dynamic>? before) {
    if (before != null) {
      final restore = Map<String, dynamic>.of(before);
      update((d) => d.copyWith(modelSelection: restore));
      return;
    }
    final s = resolveSelection(c, null);
    if (s == null) return;
    update((d) => d.copyWith(
        modelSelection: {'providerId': s.providerId, 'modelId': s.modelId}));
  }
}

extension ComposerSelectionWrite on ComposerDraftNotifier {
  void selectProvider(ModelCatalog c, String providerId) {
    final models = c.modelsOf(providerId);
    if (models.isEmpty) return;
    _write(providerId, models.first);
  }

  void selectModel(ModelCatalog c, ModelOption m) => _write(m.providerId, m);

  /// Take the session's own selection as the draft's. Used when the session
  /// moved without this composer (a pick in the model sheet, another client):
  /// the stale draft pick would otherwise win the next send and undo it.
  void adoptSessionSelection(Map<String, dynamic> selection) => update(
      (d) => d.copyWith(modelSelection: Map<String, dynamic>.of(selection)));

  void selectThought(ToolbarSelection s, int i) => update((d) => d.copyWith(modelSelection: {
        ...?d.modelSelection,
        'providerId': s.providerId,
        'modelId': s.modelId,
        'thought': i,
      }));

  void _write(String pid, ModelOption m) => update((d) {
        // Reference applyDraftModelSelection (useDraftConfigControl.ts:75-80 @82a618d4):
        // a level belongs to the model it was chosen for, so a switch never
        // carries the old one across. An explicit pick takes the highest level
        // (completeNewModelSelection values.at(-1)).
        final t = m.thoughtLevels.isEmpty ? null : m.thoughtLevels.length - 1;
        final sel = <String, dynamic>{'providerId': pid, 'modelId': m.id};
        if (t != null) sel['thought'] = t;
        return d.copyWith(modelSelection: sel);
      });
}
