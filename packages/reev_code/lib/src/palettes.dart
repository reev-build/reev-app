import 'package:material_ui/material_ui.dart';

import 'models.dart';

/// Appearance > Code themes: the reference's own palettes, by the id it stores.
///
/// The reference types this setting as shiki's bundled theme set
/// (`BundledTheme`, packages/ui/src/lib/codePreviewSettings.ts:8,11-12) and
/// defaults to `github-light` / `github-dark` (:18-24). We offer six of those
/// ids; nothing here is invented, and [CodePalette.id] is the value to store
/// and send. [CodePalette.label] is our display name: five are the theme's own
/// `displayName`, and Dracula's is not (upstream says "Dracula Theme", which
/// reads like a package name in a select next to "One Dark Pro"). The label is
/// the only divergence, and it is deliberate - do not "fix" it toward upstream.
///
/// Values come from @shikijs/themes 4.6.1, one JSON per id, resolved with this
/// method (three passes were tried; the first two are wrong):
///
///  1. First matching rule in file order. Wrong: Dracula comes out with a pink
///     plain-text colour.
///  2. Most specific scope wins. Wrong: Dracula comes out with a white keyword,
///     because the most specific string rules in these files are exceptions
///     like `string.regexp.arbitrary-repitition`.
///  3. What is used here: prefer the rule whose scope is exactly the kind, then
///     the shortest matching scope prefix, then the earliest rule. Its output
///     is recognisable as the theme itself, which is the check that matters
///     when a rule engine offers several defensible answers.
///
/// Two kinds are not styled by every theme, and the fallback is recorded per
/// palette rather than hidden: GitHub Light and Dark style neither
/// `entity.name.type` nor `entity.name.function`, so both fall back to
/// `editor.foreground`, and Dracula's `variable` falls back the same way.
/// A seventh theme: fetch
/// `cdn.jsdelivr.net/npm/@shikijs/themes@4.6.1/dist/<id>.mjs`, run pass 3, and
/// look at the result before trusting it.
class CodePalette {
  const CodePalette({
    required this.id,
    required this.label,
    required this.dark,
    required this.background,
    required this.foreground,
    required this.comment,
    required this.keyword,
    required this.string,
    required this.number,
    required this.type,
    required this.function,
    required this.variable,
    this.typeFromFallback = false,
    this.functionFromFallback = false,
    this.variableFromFallback = false,
  });

  /// The shiki theme id: what we store, and what the reference would accept.
  final String id;

  /// The label in the select. See the library comment about Dracula.
  final String label;

  /// Whether the theme itself is a dark one. Used to pick the light or dark
  /// half of the setting, never to guess from the app's brightness alone.
  final bool dark;

  final Color background;
  final Color foreground;
  final Color comment;
  final Color keyword;
  final Color string;
  final Color number;
  final Color type;
  final Color function;
  final Color variable;

  /// True when the theme has no rule for that kind and the colour is
  /// `editor.foreground`. Kept so a caller can tell a real choice from a gap.
  final bool typeFromFallback;
  final bool functionFromFallback;
  final bool variableFromFallback;
}

const _ghLight = CodePalette(
  id: 'github-light',
  label: 'GitHub Light',
  dark: false,
  background: Color(0xFFFFFFFF),
  foreground: Color(0xFF24292E),
  comment: Color(0xFF6A737D),
  keyword: Color(0xFFD73A49),
  string: Color(0xFF032F62),
  number: Color(0xFF005CC5),
  type: Color(0xFF24292E),
  function: Color(0xFF24292E),
  variable: Color(0xFFE36209),
  typeFromFallback: true,
  functionFromFallback: true,
);

const _ghDark = CodePalette(
  id: 'github-dark',
  label: 'GitHub Dark',
  dark: true,
  background: Color(0xFF24292E),
  foreground: Color(0xFFE1E4E8),
  comment: Color(0xFF6A737D),
  keyword: Color(0xFFF97583),
  string: Color(0xFF9ECBFF),
  number: Color(0xFF79B8FF),
  type: Color(0xFFE1E4E8),
  function: Color(0xFFE1E4E8),
  variable: Color(0xFFFFAB70),
  typeFromFallback: true,
  functionFromFallback: true,
);

const _solLight = CodePalette(
  id: 'solarized-light',
  label: 'Solarized Light',
  dark: false,
  background: Color(0xFFFDF6E3),
  foreground: Color(0xFF657B83),
  comment: Color(0xFF93A1A1),
  keyword: Color(0xFF859900),
  string: Color(0xFF2AA198),
  number: Color(0xFFD33682),
  type: Color(0xFFCB4B16),
  function: Color(0xFF268BD2),
  variable: Color(0xFF268BD2),
);

const _solDark = CodePalette(
  id: 'solarized-dark',
  label: 'Solarized Dark',
  dark: true,
  background: Color(0xFF002B36),
  foreground: Color(0xFF839496),
  comment: Color(0xFF586E75),
  keyword: Color(0xFF859900),
  string: Color(0xFF2AA198),
  number: Color(0xFFD33682),
  type: Color(0xFFCB4B16),
  function: Color(0xFF268BD2),
  variable: Color(0xFF268BD2),
);

const _oneDark = CodePalette(
  id: 'one-dark-pro',
  label: 'One Dark Pro',
  dark: true,
  background: Color(0xFF282C34),
  foreground: Color(0xFFABB2BF),
  comment: Color(0xFF7F848E),
  keyword: Color(0xFFC678DD),
  string: Color(0xFF98C379),
  number: Color(0xFFD19A66),
  type: Color(0xFFE5C07B),
  function: Color(0xFF61AFEF),
  variable: Color(0xFFE06C75),
);

const _dracula = CodePalette(
  id: 'dracula',
  label: 'Dracula',
  dark: true,
  background: Color(0xFF282A36),
  foreground: Color(0xFFF8F8F2),
  comment: Color(0xFF6272A4),
  keyword: Color(0xFFFF79C6),
  string: Color(0xFFF1FA8C),
  number: Color(0xFFBD93F9),
  type: Color(0xFF8BE9FD),
  function: Color(0xFF50FA7B),
  variable: Color(0xFFF8F8F2),
  variableFromFallback: true,
);

/// The six themes, keyed by the label we store in the pref.
const codePalettes = <String, CodePalette>{
  'GitHub Light': _ghLight,
  'GitHub Dark': _ghDark,
  'Solarized Light': _solLight,
  'Solarized Dark': _solDark,
  'One Dark Pro': _oneDark,
  'Dracula': _dracula,
};

/// The colour a token kind takes from [p]. One mapping, used by the code
/// viewer's span builder and by the diff's, so the two cannot drift.
Color codePaletteColor(CodePalette p, CodeTokenKind k) => switch (k) {
  CodeTokenKind.plain ||
  CodeTokenKind.punctuation ||
  CodeTokenKind.operator => p.foreground,
  CodeTokenKind.keyword => p.keyword,
  CodeTokenKind.string => p.string,
  CodeTokenKind.comment => p.comment,
  CodeTokenKind.number => p.number,
  CodeTokenKind.type => p.type,
  CodeTokenKind.function => p.function,
  CodeTokenKind.variable => p.variable,
};

/// The palette for a stored theme name, or null when the name is not one of
/// ours. Null means "keep the design tokens", which is what every surface
/// rendered before the setting was wired, so an unknown stored value cannot
/// repaint anything.
CodePalette? codePaletteFor(String? name) =>
    name == null ? null : codePalettes[name];

/// The palette the surfaces should use: [light] for a light app, [dark] for a
/// dark one. Each name falls back to the matching half's default when it is not
/// one of ours, so a half-wired pref never leaves a surface uncoloured.
CodePalette codePaletteForMode({
  required String? light,
  required String? dark,
  required bool isDark,
}) {
  final wanted = codePaletteFor(isDark ? dark : light);
  if (wanted != null) return wanted;
  return isDark ? _ghDark : _ghLight;
}
