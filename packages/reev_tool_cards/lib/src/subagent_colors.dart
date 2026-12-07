import 'package:material_ui/material_ui.dart';

/// Subagent identity colours, ported from the reference's subagentColors.ts.
///
/// A subagent's colour is a function of its name, so the same agent is the same
/// colour in a card, a side tab and the settings swatch with no state to keep
/// in sync. The order below is load-bearing: the hash picks an index into it,
/// so reordering the list repaints every subagent in the app.
const subagentColorCycle = <String>[
  'yellow',
  'red',
  'orange',
  'green',
  'cyan',
  'blue',
  'purple',
  'pink',
];

/// The colour name for a subagent: `hash = hash * 31 + charCode` in unsigned
/// 32-bit arithmetic, then modulo the cycle (subagentColors.ts
/// `resolveSubagentColorFromName`). Never null and never empty: an empty name
/// hashes to 0 and gets the first colour, so a card always has a colour to
/// paint and there is no "no colour" state for a renderer to handle.
String resolveSubagentColorName(String name) {
  var hash = 0;
  for (final unit in name.codeUnits) {
    hash = (hash * 31 + unit) & 0xFFFFFFFF;
  }
  return subagentColorCycle[hash % subagentColorCycle.length];
}

/// The colour name an Agent call carried on its own input, or null when it carried none or a name
/// this build does not paint.
///
/// The engine stamps the colour a profile was given in settings onto the call's input, which is the
/// half of a tool call the transcript stores and re-reads on reload. Null is the signal to fall back
/// to the name hash, so a profile that never had a colour keeps the colour it always had.
String? subagentColorFromWire(Object? value) {
  final s = value is String ? value.trim().toLowerCase() : '';
  if (s.isEmpty || !subagentColorCycle.contains(s)) return null;
  return s;
}

/// The text colour for a colour name: the reference paints a subagent name as
/// coloured text, so these are Tailwind's 700 shades on light and 300 on dark
/// (`SUBAGENT_TEXT_COLOR_CLASS`), not the 500-level swatches the settings
/// picker shows. Values are Tailwind v3's palette.
Color subagentTextColor(String colorName, Brightness brightness) {
  final dark = brightness == Brightness.dark;
  return switch (colorName) {
    'yellow' => dark ? const Color(0xFFFCD34D) : const Color(0xFFB45309),
    'red' => dark ? const Color(0xFFFDA4AF) : const Color(0xFFBE123C),
    'orange' => dark ? const Color(0xFFFDBA74) : const Color(0xFFC2410C),
    'green' => dark ? const Color(0xFF6EE7B7) : const Color(0xFF047857),
    'cyan' => dark ? const Color(0xFF67E8F9) : const Color(0xFF0E7490),
    'blue' => dark ? const Color(0xFF7DD3FC) : const Color(0xFF0369A1),
    'purple' => dark ? const Color(0xFFC4B5FD) : const Color(0xFF6D28D9),
    'pink' => dark ? const Color(0xFFF9A8D4) : const Color(0xFFBE185D),
    // Only reachable if a caller passes a name the cycle does not contain; the
    // grey is the settings picker's own fallback swatch.
    _ => const Color(0xFF9CA3AF),
  };
}
