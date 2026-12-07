// Port of workflow-timeline/useWorkflowSettingsModelChoices.ts as a pure
// choices model. The hook's reactive pieces (the registry view read, the memo)
// belong to the widget; everything the settings popover and the confirmation
// window must agree on lives here: one list (the session model first), one
// trigger word, one "switching models takes the registry default thought
// level" rule. If each surface wrote its own, one day the confirm window would
// offer models the popover does not.
import 'model_picker_codec.dart';
import 'thought_levels.dart';
import 'subagent_model_label.dart';
import 'workflow_run_settings.dart';

/// Menu value of the "session model" entry: outside encodeCustomModelValue's
/// range (no "/"), so it never collides with a real model.
const String workflowSessionModelValue = 'workflow-settings:session-model';

/// One entry of the model menu.
class ModelSelectGroupItem {
  const ModelSelectGroupItem({
    required this.key,
    required this.value,
    required this.name,
    this.badgeLabel,
  });
  final String key;
  final String value;
  final String name;
  final String? badgeLabel;
}

/// A menu group (one provider's models in the reference).
class ModelSelectGroup {
  const ModelSelectGroup({required this.key, required this.items, this.label});
  final String key;
  final String? label;
  final List<ModelSelectGroupItem> items;
}

/// How one model choice looks on screen.
class WorkflowSettingsModelFace<T> {
  const WorkflowSettingsModelFace({
    required this.value,
    required this.triggerLabel,
    required this.unavailable,
    this.thoughtOption,
  });

  /// Menu value (the session model carries the placeholder value).
  final String value;

  /// Name on the trigger: the session model's name, or the canonical
  /// string's human name.
  final String triggerLabel;

  /// The catalog has loaded and does not list it: deleted or disabled.
  final bool unavailable;

  /// Its thought option; null without levels (or when unavailable).
  final T? thoughtOption;
}

/// The catalog snapshot the choices are computed from (what the hook read
/// from the registry view).
///
/// INFERRED seams: [thoughtOptionFor] stands in for
/// modelThoughtOption.resolveModelThoughtOption (not in the export; the
/// thought level cycle control is a widget concern, so the option is the
/// generic T the widget picks), [defaultThoughtLevelFor] for
/// provider.completeNewModelSelection (not in the export). The menu value
/// encoder lives in model_picker_codec.dart.
class WorkflowSettingsModelCatalog<T> {
  const WorkflowSettingsModelCatalog({
    required this.ready,
    this.groups = const [],
    this.providerName,
    this.thoughtOptionFor,
    this.defaultThoughtLevelFor,
  });

  /// The registry view has loaded (the fields stay disabled until it has).
  final bool ready;

  /// The model menu WITHOUT the session-model first entry (added by the
  /// widget; the reference hook exposes it as a separate item).
  final List<ModelSelectGroup> groups;

  /// providerId -> provider name in the session model list.
  final String? Function(String providerId)? providerName;

  /// Thought option for a listed model; null means the model has no levels.
  final T? Function({
    required String providerId,
    required String modelId,
    String? currentLevel,
  })? thoughtOptionFor;

  /// Registry default reasoning level for a freshly picked model.
  final String? Function(String providerId, String modelId)?
      defaultThoughtLevelFor;
}

/// The choices surface shared by the settings popover and the confirmation
/// window. All pure: construct it from the current catalog snapshot, then
/// [describe] the current model and [pick] new ones.
class WorkflowSettingsModelChoices<T> {
  WorkflowSettingsModelChoices({
    required this.formatMessage,
    required WorkflowSettingsModelCatalog<T> catalog,
    ({String providerId, String modelId})? sessionModel,
  }) : _catalog = catalog {
    sessionModelName = sessionModel == null
        ? formatMessage(
            'chat.toolCall.workflow.run.settings.model.sessionFallback')
        : formatProviderModelLabel(
            sessionModel.providerId,
            catalog.providerName?.call(sessionModel.providerId),
            sessionModel.modelId,
          );
    sessionBadge =
        formatMessage('chat.toolCall.workflow.run.settings.model.session');
    sessionModelItem = ModelSelectGroupItem(
      key: 'workflow-settings:session-model',
      value: workflowSessionModelValue,
      name: sessionModelName,
      badgeLabel: sessionBadge,
    );
  }

  final FormatMessage formatMessage;
  final WorkflowSettingsModelCatalog<T> _catalog;

  /// Name of the session-model first entry (the session's own model name, or
  /// the fallback word when the session model is unknown).
  late final String sessionModelName;

  /// Badge of the session-model entry.
  late final String sessionBadge;

  /// The session-model menu entry (prepended by the widget).
  late final ModelSelectGroupItem sessionModelItem;

  /// Catalog not loaded yet (the fields stay disabled until then).
  bool get loading => !_catalog.ready;

  /// Catalog loaded and lists no model at all: the model field falls back to
  /// a sentence.
  bool get noCatalog => _catalog.ready && _catalog.groups.isEmpty;

  /// providerId -> provider name (the hook's providerName read; the model
  /// line's labelOf needs it to describe a concrete canonical string).
  String? Function(String providerId)? get providerName =>
      _catalog.providerName;

  List<ModelSelectGroup> get groups => _catalog.groups;

  /// One model choice -> its on-screen face.
  WorkflowSettingsModelFace<T> describe(WorkflowRunSettingsModel model) {
    final value = switch (model) {
      SessionSettingsModel() => workflowSessionModelValue,
      ConcreteSettingsModel() =>
        encodeCustomModelValue(model.providerId, model.modelId),
    };
    final listed = _catalog.groups
        .any((group) => group.items.any((item) => item.value == value));
    // Catalog loaded but the model is not in it: deleted or disabled. The
    // surface waits for the user to pick another; keeping it would only have
    // the agent answer model_unavailable (the tool's "the kept model is no
    // longer available" failure, said BEFORE the click).
    final unavailable = model is ConcreteSettingsModel &&
        _catalog.ready &&
        _catalog.groups.isNotEmpty &&
        !listed;
    final canonical = workflowRunSettingsModelCanonical(model);
    final triggerLabel = model is SessionSettingsModel || canonical == null
        ? sessionModelName
        : describeWorkflowSubagentModel(
            canonical,
            WorkflowSubagentModelDeps(
              formatMessage: formatMessage,
              providerName: _catalog.providerName,
            ),
          ).name;
    final T? thoughtOption;
    if (model is ConcreteSettingsModel && _catalog.ready && !unavailable) {
      thoughtOption = _catalog.thoughtOptionFor?.call(
        providerId: model.providerId,
        modelId: model.modelId,
        currentLevel: model.level,
      );
    } else {
      thoughtOption = null;
    }
    return WorkflowSettingsModelFace(
      value: value,
      triggerLabel: triggerLabel,
      unavailable: unavailable,
      thoughtOption: thoughtOption,
    );
  }

  /// A menu pick -> the new model choice. Switching models takes the registry
  /// default thought level; picking the SAME model keeps the current level.
  WorkflowRunSettingsModel pick(
      String value, WorkflowRunSettingsModel current) {
    if (value == workflowSessionModelValue) return const SessionSettingsModel();
    final picked = parseModelPickerValue(value);
    final String? level;
    if (current is ConcreteSettingsModel &&
        current.providerId == picked.providerId &&
        current.modelId == picked.modelId) {
      level = current.level;
    } else if (_catalog.ready) {
      level = _catalog.defaultThoughtLevelFor
          ?.call(picked.providerId, picked.modelId);
    } else {
      level = null;
    }
    return ConcreteSettingsModel(
      providerId: picked.providerId,
      modelId: picked.modelId,
      level: level,
    );
  }
}

/// One registry model, as plain data a host maps its own catalog into (the
/// app's composer ModelCatalog: providerId, modelId, the reasoning wire
/// values). The original reads the registry view; the pane keeps the seam.
class WorkflowCatalogModel {
  const WorkflowCatalogModel({
    required this.providerId,
    required this.modelId,
    this.thoughtValues = const [],
  });
  final String providerId;
  final String modelId;

  /// optionSpecs.reasoningLevel.values, in registry order. Empty: no levels.
  final List<String> thoughtValues;
}

/// buildRegistryModelSelectGroups + resolveModelThoughtOption +
/// completeNewModelSelection, folded into one catalog builder for hosts:
/// one group per provider (item names are the raw modelIds, the original's
/// `name: modelId`), item values the `custom:` codec. Switching models takes
/// the registry default thought level = the LAST reasoning value
/// (completeNewModelSelection's `values.at(-1)`).
WorkflowSettingsModelCatalog<ThoughtLevelOption>
    buildWorkflowSettingsModelCatalog({
  required List<({String providerId, String providerName})> providers,
  required List<WorkflowCatalogModel> models,
  required String Function(String dottedId) format,
}) {
  String? providerName(String providerId) {
    for (final p in providers) {
      if (p.providerId == providerId) return p.providerName;
    }
    return null;
  }

  WorkflowCatalogModel? find(String providerId, String modelId) {
    for (final m in models) {
      if (m.providerId == providerId && m.modelId == modelId) return m;
    }
    return null;
  }

  return WorkflowSettingsModelCatalog<ThoughtLevelOption>(
    ready: true,
    groups: [
      for (final p in providers)
        ModelSelectGroup(
          key: 'registry-provider:${p.providerId}',
          label: p.providerName,
          items: [
            for (final m in models)
              if (m.providerId == p.providerId)
                ModelSelectGroupItem(
                  key: 'registry-provider:${p.providerId}:${m.modelId}',
                  value: encodeCustomModelValue(m.providerId, m.modelId),
                  name: m.modelId,
                ),
          ],
        ),
    ],
    providerName: providerName,
    thoughtOptionFor: ({required providerId, required modelId, currentLevel}) {
      final m = find(providerId, modelId);
      if (m == null || m.thoughtValues.isEmpty) return null;
      return resolveThoughtLevelOption(
        values: m.thoughtValues,
        currentLevel: currentLevel,
        format: format,
      );
    },
    defaultThoughtLevelFor: (providerId, modelId) {
      final values = find(providerId, modelId)?.thoughtValues;
      return values == null || values.isEmpty ? null : values.last;
    },
  );
}
