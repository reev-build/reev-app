// INFERRED seam. The originals (zcodeSessionProjection parse/formatModelPickerValue,
// modelTriggerDisplay formatProviderModelLabel, thoughtLevelLabels) are not in the
// exports. Shape taken from the reference comments: the canonical model string is
// `providerId/modelId[$reasoningLevel]`; subagent-model-label.ts splits at the FIRST
// "/" (provider) and the first "$" of the rest (level). Replace this file when the
// originals arrive.

class ParsedModelPicker {
  const ParsedModelPicker({required this.providerId, required this.modelId, this.reasoningLevel});
  final String providerId;
  final String modelId;
  final String? reasoningLevel;
}

/// Parses `providerId/modelId[$level]`. Throws [FormatException] when the
/// provider or model segment is missing (callers fall back to the bare string).
ParsedModelPicker parseModelPickerValue(String value) {
  final slash = value.indexOf('/');
  if (slash <= 0) throw FormatException('model value has no provider segment', value);
  final providerId = value.substring(0, slash);
  final rest = value.substring(slash + 1);
  final dollar = rest.indexOf(r'$');
  final modelId = dollar >= 0 ? rest.substring(0, dollar) : rest;
  if (modelId.isEmpty) throw FormatException('model value has no model segment', value);
  final level = dollar > 0 ? rest.substring(dollar + 1) : null;
  return ParsedModelPicker(
    providerId: providerId,
    modelId: modelId,
    reasoningLevel: level == null || level.isEmpty ? null : level,
  );
}

String formatModelPickerValue(ParsedModelPicker p) =>
    p.reasoningLevel == null ? '${p.providerId}/${p.modelId}' : '${p.providerId}/${p.modelId}\$${p.reasoningLevel}';

/// Provider ids whose models show only the model name. INFERRED: the built-in
/// family ids are not in the export, so the default is empty (every provider
/// with a resolved name shows `name/model`).
const Set<String> builtinModelFamilyProviderIds = <String>{};

/// Model label: built-in families show the model name only; custom providers
/// show `providerName/modelId`. No resolved name falls back to the bare modelId
/// (never the provider id).
String formatProviderModelLabel(String providerId, String? providerName, String modelId) {
  if (builtinModelFamilyProviderIds.contains(providerId)) return modelId;
  if (providerName == null || providerName.isEmpty) return modelId;
  return '$providerName/$modelId';
}

/// Label message id for a reasoning level, null when the shared table has no
/// entry (the level is then shown raw). INFERRED: the table is not in the export.
typedef ThoughtLevelLabelId = String? Function(String level);

String? noThoughtLevelLabelId(String level) => null;

/// INFERRED: zcodeCustomModelValue.encodeCustomModelValue is not in the
/// export. The menu value of a concrete model; the reference parses it back
/// with parseModelPickerValue, so it is the canonical `providerId/modelId`
/// without a level. The session-model placeholder
/// ("workflow-settings:session-model") is outside this range by construction
/// (it has no "/"), which is exactly what the reference relies on.
String encodeCustomModelValue(String providerId, String modelId) => '$providerId/$modelId';
