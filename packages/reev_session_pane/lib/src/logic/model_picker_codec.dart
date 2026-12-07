// Port of @zcode/shared custom-model-value.ts (encode/decodeCustomModelValue),
// model-selection.ts (parse/formatModelPickerValue), the ui override
// zcodeSessionProjection.parseModelPickerValue (custom: values decode first),
// model-provider-family.ts (the built-in family id set behind
// formatProviderModelLabel) and v4/composer/modelTriggerDisplay.ts
// (formatProviderModelLabel itself). Verified against zai-org/ZCode v4.0.0
// (2026-11-23); replaces the earlier INFERRED seams.

import 'thought_levels.dart';

export 'thought_levels.dart' show ThoughtLevelLabelId, thoughtLevelLabelId;

class ParsedModelPicker {
  const ParsedModelPicker(
      {required this.providerId, required this.modelId, this.reasoningLevel});
  final String providerId;
  final String modelId;
  final String? reasoningLevel;
}

/// custom-model-value.ts CUSTOM_MODEL_VALUE_PREFIX.
const String customModelValuePrefix = 'custom:';

String _safeDecode(String value) {
  try {
    return Uri.decodeComponent(value);
  } catch (_) {
    return value;
  }
}

/// encodeCustomModelValue: the menu value of a concrete model
/// (`custom:<enc(providerId)>[:<enc(modelName)>]`). The session-model
/// placeholder ("workflow-settings:session-model") is outside this range by
/// construction (no prefix), which is exactly what the reference relies on.
String encodeCustomModelValue(String providerId, [String? modelName]) {
  final encodedProviderId = Uri.encodeComponent(providerId);
  if (modelName == null || modelName.isEmpty) {
    return '$customModelValuePrefix$encodedProviderId';
  }
  return '$customModelValuePrefix$encodedProviderId:${Uri.encodeComponent(modelName)}';
}

/// decodeCustomModelValue: null for non-custom values; the legacy
/// `custom:builtin:<family>:<model>` shape keeps its two-segment providerId.
({String providerId, String? modelName})? decodeCustomModelValue(String value) {
  if (!value.startsWith(customModelValuePrefix)) return null;
  final body = value.substring(customModelValuePrefix.length);
  final separatorIndex = body.indexOf(':');
  if (separatorIndex < 0) {
    return (providerId: _safeDecode(body), modelName: null);
  }
  final legacyParts = body.split(':');
  if (legacyParts.length >= 3 && legacyParts[0] == 'builtin') {
    return (
      providerId: '${legacyParts[0]}:${legacyParts[1]}',
      modelName: _safeDecode(legacyParts.sublist(2).join(':')),
    );
  }
  return (
    providerId: _safeDecode(body.substring(0, separatorIndex)),
    modelName: _safeDecode(body.substring(separatorIndex + 1)),
  );
}

/// The ui override (zcodeSessionProjection.parseModelPickerValue): a
/// `custom:` display value with both segments decodes to the strict pair;
/// anything else is the shared canonical parse.
///
/// The shared parse (model-selection.ts): trim; provider up to the FIRST
/// "/"; a reasoning level only when "$" splits the rest into two non-empty
/// segments (a leading or trailing "$" stays part of the model id). Segments
/// trim and must be non-empty (the zod schema's trim + min(1)); violations
/// throw [FormatException] and callers keep the bare string.
ParsedModelPicker parseModelPickerValue(String value) {
  final custom = decodeCustomModelValue(value);
  if (custom != null &&
      custom.providerId.isNotEmpty &&
      (custom.modelName?.isNotEmpty ?? false)) {
    return ParsedModelPicker(
        providerId: custom.providerId, modelId: custom.modelName!);
  }
  final normalized = value.trim();
  final separatorIndex = normalized.indexOf('/');
  if (separatorIndex <= 0) {
    throw FormatException('model value has no provider segment', value);
  }
  final providerId = normalized.substring(0, separatorIndex).trim();
  final rawModelId = normalized.substring(separatorIndex + 1);
  final reasoningIndex = rawModelId.indexOf(r'$');
  final String modelId;
  final String? level;
  if (reasoningIndex <= 0 || reasoningIndex >= rawModelId.length - 1) {
    modelId = rawModelId.trim();
    level = null;
  } else {
    modelId = rawModelId.substring(0, reasoningIndex).trim();
    level = rawModelId.substring(reasoningIndex + 1).trim();
  }
  if (providerId.isEmpty ||
      modelId.isEmpty ||
      (level != null && level.isEmpty)) {
    throw FormatException('model value has an empty segment', value);
  }
  return ParsedModelPicker(
      providerId: providerId, modelId: modelId, reasoningLevel: level);
}

/// formatModelPickerValue (model-selection.ts): `providerId/modelId[$level]`.
/// Display-only, not a reversible serialization (the comment's own words).
String formatModelPickerValue(ParsedModelPicker p) => p.reasoningLevel == null
    ? '${p.providerId}/${p.modelId}'
    : '${p.providerId}/${p.modelId}\$${p.reasoningLevel}';

/// model-provider-family.ts MODEL_PROVIDER_FAMILY_ID_BY_PROVIDER_ID: the six
/// built-in Z.ai / BigModel plan entries (BUILTIN_MODEL_PROVIDER_IDS). Their
/// connection names are product-fixed entry points; folding them into model
/// copy would repeat the plan word.
const Set<String> builtinModelFamilyProviderIds = <String>{
  'account:zai-individual-coding-plan',
  'account:zai-team-coding-plan',
  'account:zai-start-plan',
  'account:bigmodel-individual-coding-plan',
  'account:bigmodel-team-coding-plan',
  'account:bigmodel-start-plan',
};

/// formatProviderModelLabel: built-in families show the model name only;
/// custom providers show `providerName/modelId`. No resolved name falls back
/// to the bare modelId (never the provider id).
String formatProviderModelLabel(
    String providerId, String? providerName, String modelId) {
  if (builtinModelFamilyProviderIds.contains(providerId)) return modelId;
  final name = providerName?.trim() ?? '';
  return name.isNotEmpty ? '$name/$modelId' : modelId;
}
