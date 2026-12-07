// Port of chat-input-toolbar/thoughtLevelLabels.ts (the shared level-word
// table), thoughtLevelOptions.ts (the "no thought level" value set) and
// lib/modelThoughtOption.ts (resolveModelThoughtOption). Verified against
// zai-org/ZCode v4.0.0 (2026-11-23): the table, the off-value set and the
// currentValue rule are verbatim; only the label lookup adapts to the
// pane's dotted-id -> camelCase string tables.

/// Message-id lookup for a reasoning level, null when the shared table has
/// no entry (the level is then shown raw, the provider's own name).
typedef ThoughtLevelLabelId = String? Function(String level);

/// thoughtLevelLabels.ts THOUGHT_LEVEL_LABEL_IDS: aliases collapse onto one
/// word set (off/on/minimal/low/medium/high/xhigh/max/ultra).
const Map<String, String> _thoughtLevelLabelIds = {
  'disabled': 'chat.toolbar.thoughtLevel.value.off',
  'false': 'chat.toolbar.thoughtLevel.value.off',
  'no': 'chat.toolbar.thoughtLevel.value.off',
  'none': 'chat.toolbar.thoughtLevel.value.off',
  'nothink': 'chat.toolbar.thoughtLevel.value.off',
  'no-think': 'chat.toolbar.thoughtLevel.value.off',
  'no_think': 'chat.toolbar.thoughtLevel.value.off',
  'off': 'chat.toolbar.thoughtLevel.value.off',
  'enable': 'chat.toolbar.thoughtLevel.value.on',
  'enabled': 'chat.toolbar.thoughtLevel.value.on',
  'on': 'chat.toolbar.thoughtLevel.value.on',
  'true': 'chat.toolbar.thoughtLevel.value.on',
  'low': 'chat.toolbar.thoughtLevel.value.low',
  'minimal': 'chat.toolbar.thoughtLevel.value.minimal',
  'medium': 'chat.toolbar.thoughtLevel.value.medium',
  'high': 'chat.toolbar.thoughtLevel.value.high',
  'extra-high': 'chat.toolbar.thoughtLevel.value.xhigh',
  'extra_high': 'chat.toolbar.thoughtLevel.value.xhigh',
  'xhigh': 'chat.toolbar.thoughtLevel.value.xhigh',
  'max': 'chat.toolbar.thoughtLevel.value.max',
  'ultra': 'chat.toolbar.thoughtLevel.value.ultra',
};

/// thoughtLevelLabelId: trim + lowercase, table or null.
String? thoughtLevelLabelId(String value) =>
    _thoughtLevelLabelIds[value.trim().toLowerCase()];

/// thoughtLevelOptions.ts NO_THOUGHT_LEVEL_VALUES (the "off" aliases): zero
/// progress on the cycle control's bar, never a real pick's projection.
const Set<String> noThoughtLevelValues = {
  'disabled',
  'false',
  'no',
  'none',
  'nothink',
  'no-think',
  'no_think',
  'off',
};

/// isNoThoughtLevel on a raw value (the original reads entry.value).
bool isNoThoughtLevelValue(String value) =>
    noThoughtLevelValues.contains(value.trim().toLowerCase());

/// One selectable thought level: the wire value plus its screen label.
class ThoughtLevelEntry {
  const ThoughtLevelEntry({required this.value, required this.label});
  final String value;
  final String label;

  @override
  bool operator ==(Object other) =>
      other is ThoughtLevelEntry &&
      other.value == value &&
      other.label == label;
  @override
  int get hashCode => Object.hash(value, label);
}

/// The thought chip's option (ZCodeConfigOption, scoped to type == select):
/// the ordered levels plus the current wire value. An EMPTY currentValue
/// means the model is selected but no reasoning level is chosen yet
/// (resolveModelThoughtOption: reasoning has no default of its own).
class ThoughtLevelOption {
  const ThoughtLevelOption({required this.currentValue, required this.entries});
  final String currentValue;
  final List<ThoughtLevelEntry> entries;

  @override
  bool operator ==(Object other) {
    if (other is! ThoughtLevelOption || other.currentValue != currentValue) {
      return false;
    }
    final a = entries, b = other.entries;
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  @override
  int get hashCode => Object.hash(currentValue, Object.hashAll(entries));
}

/// resolveModelThoughtOption: currentValue is the current level only when
/// the model actually offers it, else ''. Labels come from the shared table
/// via [format] (dotted message id -> localized word); a level the table
/// does not know shows raw (getConfigOptionEntryLabel's fallback resolves
/// provider-specific names the pane cannot see, so raw is the floor).
ThoughtLevelOption resolveThoughtLevelOption({
  required List<String> values,
  String? currentLevel,
  required String Function(String dottedId) format,
}) {
  return ThoughtLevelOption(
    currentValue: currentLevel != null && values.contains(currentLevel)
        ? currentLevel
        : '',
    entries: [
      for (final value in values)
        ThoughtLevelEntry(
          value: value,
          label: switch (thoughtLevelLabelId(value)) {
            final id? => format(id),
            null => value,
          },
        ),
    ],
  );
}
