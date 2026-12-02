import '../tokens/reev_high_contrast.dart';
import 'package:material_ui/material_ui.dart';

import '../tokens/reev_colors.dart';
import '../tokens/reev_domain_colors.dart';
import '../tokens/reev_glass.dart';
import '../tokens/reev_terminal_colors.dart';
import 'reev_theme.dart';

/// One entry of the theme library (Appearance picker). The two web palettes
/// (`zai-dark`, `zai-light`) use their exact generated tokens; every other
/// theme is derived from five seed colors by [ReevThemeSpec.colors], keeping
/// status/diff/git semantics from the Zai base so meaning never changes with
/// the palette. Glass uses the same underlayAlpha fill (no extra blur).
class ReevThemeSpec {
  const ReevThemeSpec({
    required this.id,
    required this.nameEn,
    required this.nameAr,
    required this.dark,
    required this.background,
    required this.panel,
    required this.card,
    required this.foreground,
    required this.accent,
    this.exact = false,
    this.popover,
    this.secondaryOverride,
    this.borderAlpha,
    this.selectedAlpha,
    this.original = false,
  });

  /// Optional exact values from the original app's `.theme-*` CSS block.
  final Color? popover;
  final Color? secondaryOverride;
  final double? borderAlpha;
  final double? selectedAlpha;

  /// True for the 6 dark variants of the original app (picker lists them first).
  final bool original;

  /// Stable persistence id, e.g. `oled-black`.
  final String id;
  final String nameEn;
  final String nameAr;
  final bool dark;
  final Color background;
  final Color panel;
  final Color card;
  final Color foreground;
  final Color accent;

  /// True for the two web palettes whose tokens are used verbatim.
  final bool exact;

  String name(bool arabic) => arabic ? nameAr : nameEn;

  /// Four-color swatch for the picker: background, card, accent, text.
  List<Color> get swatch => [background, card, accent, foreground];

  Brightness get brightness => dark ? Brightness.dark : Brightness.light;

  static Color _over(Color c, double a) => c.withValues(alpha: a);

  static Color mix(Color a, Color b, double t) => Color.lerp(a, b, t)!;

  /// Black or white, whichever reads better on [c].
  static Color onColor(Color c) =>
      _contrast(c, const Color(0xFF000000)) >=
          _contrast(c, const Color(0xFFFFFFFF))
      ? const Color(0xFF000000)
      : const Color(0xFFFFFFFF);

  /// WCAG contrast ratio of two opaque colors.
  static double contrastRatio(Color a, Color b) => _contrast(a, b);

  static double _contrast(Color a, Color b) {
    final la = a.computeLuminance();
    final lb = b.computeLuminance();
    final hi = la > lb ? la : lb;
    final lo = la > lb ? lb : la;
    return (hi + 0.05) / (lo + 0.05);
  }

  ReevColors get colors {
    if (exact) return dark ? ReevColors.zaiDark : ReevColors.zaiLight;
    final base = dark ? ReevColors.zaiDark : ReevColors.zaiLight;
    final f = foreground;
    final line = borderAlpha ?? (dark ? 0.10 : 0.12);
    final border = _over(f, line);
    final borderHover = _over(f, line + 0.07);
    final secondary = secondaryOverride ?? mix(card, f, dark ? 0.08 : 0.06);
    final onAccent = onColor(accent);
    return base.copyWith(
      // Original variants keep the base blue accent surface (#001D3D).
      accent: original ? base.accent : mix(background, accent, 0.18),
      background: background,
      backgroundAlt: _over(card, 0.6),
      backgroundWinAlt: card,
      border: border,
      borderHover: borderHover,
      brand: accent,
      card: card,
      cardBorder: border,
      cardSelected: card,
      foreground: f,
      foregroundInverse: background,
      foregroundSubtle: _over(f, dark ? 0.62 : 0.66),
      foregroundSubtlest: _over(f, 0.34),
      header: panel,
      hover: _over(f, 0.06),
      input: card,
      inputBorder: border,
      inputBorderFocused: borderHover,
      inputBorderHover: borderHover,
      inputFocused: card,
      interactionAskSurface: original
          ? base.interactionAskSurface
          : mix(background, accent, 0.18),
      markdownInlineCode: secondary,
      menu: card,
      menuHover: secondary,
      panel: panel,
      popover: popover ?? card,
      popoverBorder: border,
      popoverForeground: f,
      popoverHeader: panel,
      primary: accent,
      primaryForeground: onAccent,
      resizeHandle: original ? base.resizeHandle : accent,
      secondary: secondary,
      selected: selectedAlpha != null
          ? _over(const Color(0xFFFFFFFF), selectedAlpha!)
          : _over(accent, 0.16),
      sidebar: background,
      surface: _over(f, 0.05),
      surfaceHover: _over(f, 0.10),
      tab: panel,
      tabActive: background,
      tabBorder: border,
      tag: secondary,
      toast: card,
      tooltip: card,
      tooltipForeground: f,
      tooltipTag: secondary,
    );
  }

  ReevGlass get glass {
    if (exact) return dark ? ReevGlass.zaiDark : ReevGlass.zaiLight;
    final base = dark ? ReevGlass.zaiDark : ReevGlass.zaiLight;
    return base.copyWith(
      headerTint: _over(panel, dark ? 0.6 : 0.70),
      headerTintOpaque: panel,
      headerBorder: _over(foreground, dark ? 0.15 : 0.12),
      headerHighlight: _over(const Color(0xFFFFFFFF), dark ? 0.10 : 0.75),
      surfaceTint: _over(card, dark ? 0.70 : 0.85),
      surfaceBorder: _over(foreground, dark ? 0.10 : 0.14),
      surfaceHighlight: _over(const Color(0xFFFFFFFF), dark ? 0.08 : 0.50),
      // Liquid Glass, neutral only: rim and sheen are white (dark) or
      // white-on-light with a foreground hairline; shadow from the theme's
      // own black level (OLED: none visible, so the rim carries the edge).
      rimLight: _over(const Color(0xFFFFFFFF), dark ? 0.28 : 0.90),
      rimDim: _over(const Color(0xFFFFFFFF), dark ? 0.05 : 0.40),
      sheenTop: _over(const Color(0xFFFFFFFF), dark ? 0.07 : 0.40),
      sheenBottom: _over(const Color(0xFFFFFFFF), dark ? 0.02 : 0.0),
      liquidShadow: [
        BoxShadow(
          color: _over(
            const Color(0xFF000000),
            dark ? (background.computeLuminance() < 0.002 ? 0.0 : 0.45) : 0.08,
          ),
          offset: Offset(0, dark ? 8 : 3),
          blurRadius: dark ? 22 : 16,
        ),
      ],
      liquidBlurFillAlpha: dark ? 0.62 : 0.72,
    );
  }

  ReevDomainColors get domain =>
      dark ? ReevDomainColors.zaiDark : ReevDomainColors.zaiLight;
  ReevTerminalColors get terminal =>
      dark ? ReevTerminalColors.zaiDark : ReevTerminalColors.zaiLight;
}

Color _c(int v) => Color(0xFF000000 | v);

/// The theme library: 12 dark + 12 light. First entry of each brightness is
/// the web default. Order is the picker order.
abstract final class ReevThemes {
  static final List<ReevThemeSpec> dark = [
    // The original app's 6 dark variants first (useTheme.ts DARK_VARIANTS,
    // colors from styles.css `.theme-*`).
    ReevThemeSpec(
      id: 'zai-dark',
      nameEn: 'Default Dark',
      nameAr: 'الافتراضي الداكن',
      dark: true,
      exact: true,
      original: true,
      background: _c(0x161616),
      panel: _c(0x202020),
      card: _c(0x2B2B2B),
      foreground: _c(0xD4D4D4),
      accent: _c(0xFFFFFF),
    ),
    ReevThemeSpec(
      id: 'oled',
      nameEn: 'OLED Black',
      nameAr: 'أسود أولد',
      dark: true,
      original: true,
      background: _c(0x000000),
      panel: _c(0x080808),
      card: _c(0x0D0D0D),
      popover: _c(0x121212),
      secondaryOverride: _c(0x1A1A1A),
      borderAlpha: 0.08,
      selectedAlpha: 0.09,
      foreground: _c(0xD4D4D4),
      accent: _c(0xFFFFFF),
    ),
    ReevThemeSpec(
      id: 'midnight',
      nameEn: 'Midnight',
      nameAr: 'منتصف الليل',
      dark: true,
      original: true,
      background: _c(0x080B12),
      panel: _c(0x0D121C),
      card: _c(0x101521),
      popover: _c(0x151C2B),
      secondaryOverride: _c(0x182030),
      borderAlpha: 0.09,
      selectedAlpha: 0.10,
      foreground: _c(0xD4D4D4),
      accent: _c(0xFFFFFF),
    ),
    ReevThemeSpec(
      id: 'graphite',
      nameEn: 'Graphite',
      nameAr: 'جرافيت',
      dark: true,
      original: true,
      background: _c(0x121212),
      panel: _c(0x181818),
      card: _c(0x1B1B1B),
      popover: _c(0x242424),
      secondaryOverride: _c(0x2B2B2B),
      borderAlpha: 0.09,
      selectedAlpha: 0.10,
      foreground: _c(0xD4D4D4),
      accent: _c(0xFFFFFF),
    ),
    ReevThemeSpec(
      id: 'navy',
      nameEn: 'Deep Navy',
      nameAr: 'أزرق بحري عميق',
      dark: true,
      original: true,
      background: _c(0x090D18),
      panel: _c(0x0E1424),
      card: _c(0x10182A),
      popover: _c(0x182238),
      secondaryOverride: _c(0x1C273E),
      borderAlpha: 0.09,
      selectedAlpha: 0.10,
      foreground: _c(0xD4D4D4),
      accent: _c(0xFFFFFF),
    ),
    ReevThemeSpec(
      id: 'dim',
      nameEn: 'Dim Dark',
      nameAr: 'داكن خافت',
      dark: true,
      original: true,
      background: _c(0x202124),
      panel: _c(0x25272A),
      card: _c(0x292B2F),
      popover: _c(0x32353A),
      secondaryOverride: _c(0x373A40),
      borderAlpha: 0.10,
      selectedAlpha: 0.10,
      foreground: _c(0xD4D4D4),
      accent: _c(0xFFFFFF),
    ),
    ReevThemeSpec(
      id: 'forest',
      nameEn: 'Forest',
      nameAr: 'غابة',
      dark: true,
      background: _c(0x0D1511),
      panel: _c(0x131E18),
      card: _c(0x1B2A21),
      foreground: _c(0xD3E3D9),
      accent: _c(0x5BD38A),
    ),
    ReevThemeSpec(
      id: 'ocean',
      nameEn: 'Ocean',
      nameAr: 'محيط',
      dark: true,
      background: _c(0x0A1719),
      panel: _c(0x102225),
      card: _c(0x173034),
      foreground: _c(0xD0E6E8),
      accent: _c(0x3CC8D6),
    ),
    ReevThemeSpec(
      id: 'violet',
      nameEn: 'Violet',
      nameAr: 'بنفسجي',
      dark: true,
      background: _c(0x140F1E),
      panel: _c(0x1C1530),
      card: _c(0x271E40),
      foreground: _c(0xE0D8F2),
      accent: _c(0xB58CFF),
    ),
    ReevThemeSpec(
      id: 'rose-dark',
      nameEn: 'Rose',
      nameAr: 'وردي',
      dark: true,
      background: _c(0x1A0E12),
      panel: _c(0x25141A),
      card: _c(0x331B24),
      foreground: _c(0xF0D8DE),
      accent: _c(0xFF6B8A),
    ),
    ReevThemeSpec(
      id: 'amber-dark',
      nameEn: 'Amber',
      nameAr: 'كهرماني',
      dark: true,
      background: _c(0x1A1510),
      panel: _c(0x241D15),
      card: _c(0x31281C),
      foreground: _c(0xEADFCF),
      accent: _c(0xFFB454),
    ),
    ReevThemeSpec(
      id: 'nord-dark',
      nameEn: 'Nord',
      nameAr: 'نورد',
      dark: true,
      background: _c(0x2E3440),
      panel: _c(0x353C4A),
      card: _c(0x3B4252),
      foreground: _c(0xE5E9F0),
      accent: _c(0x88C0D0),
    ),
    ReevThemeSpec(
      id: 'dusk',
      nameEn: 'Dusk',
      nameAr: 'الغسق',
      dark: true,
      background: _c(0x282A36),
      panel: _c(0x2F3141),
      card: _c(0x383A4C),
      foreground: _c(0xF0F0F5),
      accent: _c(0xBD93F9),
    ),
    ReevThemeSpec(
      id: 'solar-dark',
      nameEn: 'Solar Dark',
      nameAr: 'شمسي داكن',
      dark: true,
      background: _c(0x002B36),
      panel: _c(0x03323E),
      card: _c(0x073B48),
      foreground: _c(0xD3DADA),
      accent: _c(0x2AA198),
    ),
  ];

  static final List<ReevThemeSpec> light = [
    ReevThemeSpec(
      id: 'zai-light',
      nameEn: 'Default Light',
      nameAr: 'الافتراضي الفاتح',
      dark: false,
      exact: true,
      background: _c(0xF8F8F8),
      panel: _c(0xFFFFFF),
      card: _c(0xFFFFFF),
      foreground: _c(0x0D0D0D),
      accent: _c(0x000000),
    ),
    ReevThemeSpec(
      id: 'pure-white',
      nameEn: 'Pure White',
      nameAr: 'أبيض نقي',
      dark: false,
      background: _c(0xFFFFFF),
      panel: _c(0xFFFFFF),
      card: _c(0xF4F4F5),
      foreground: _c(0x0A0A0A),
      accent: _c(0x111111),
    ),
    ReevThemeSpec(
      id: 'paper',
      nameEn: 'Paper',
      nameAr: 'ورقي',
      dark: false,
      background: _c(0xFAF7F2),
      panel: _c(0xFFFDF9),
      card: _c(0xFFFFFF),
      foreground: _c(0x2B2620),
      accent: _c(0x8A5A2B),
    ),
    ReevThemeSpec(
      id: 'sky',
      nameEn: 'Sky',
      nameAr: 'سماوي',
      dark: false,
      background: _c(0xEEF5FF),
      panel: _c(0xF8FBFF),
      card: _c(0xFFFFFF),
      foreground: _c(0x0F1B33),
      accent: _c(0x2563EB),
    ),
    ReevThemeSpec(
      id: 'mint',
      nameEn: 'Mint',
      nameAr: 'نعناعي',
      dark: false,
      background: _c(0xEFF8F3),
      panel: _c(0xF8FCFA),
      card: _c(0xFFFFFF),
      foreground: _c(0x10241A),
      accent: _c(0x15803D),
    ),
    ReevThemeSpec(
      id: 'lavender',
      nameEn: 'Lavender',
      nameAr: 'لافندر',
      dark: false,
      background: _c(0xF5F0FF),
      panel: _c(0xFBF8FF),
      card: _c(0xFFFFFF),
      foreground: _c(0x1E1433),
      accent: _c(0x6D28D9),
    ),
    ReevThemeSpec(
      id: 'rose-light',
      nameEn: 'Rose Light',
      nameAr: 'وردي فاتح',
      dark: false,
      background: _c(0xFFF0F3),
      panel: _c(0xFFF8FA),
      card: _c(0xFFFFFF),
      foreground: _c(0x2B1018),
      accent: _c(0xBE123C),
    ),
    ReevThemeSpec(
      id: 'sand',
      nameEn: 'Sand',
      nameAr: 'رملي',
      dark: false,
      background: _c(0xFFF7EA),
      panel: _c(0xFFFBF3),
      card: _c(0xFFFFFF),
      foreground: _c(0x2A2012),
      accent: _c(0xB45309),
    ),
    ReevThemeSpec(
      id: 'slate',
      nameEn: 'Slate',
      nameAr: 'أردوازي',
      dark: false,
      background: _c(0xF1F5F9),
      panel: _c(0xF8FAFC),
      card: _c(0xFFFFFF),
      foreground: _c(0x0F172A),
      accent: _c(0x334155),
    ),
    ReevThemeSpec(
      id: 'solar-light',
      nameEn: 'Solar Light',
      nameAr: 'شمسي فاتح',
      dark: false,
      background: _c(0xFDF6E3),
      panel: _c(0xFFFBEE),
      card: _c(0xFFFFFF),
      foreground: _c(0x073642),
      accent: _c(0x1F6F9E),
    ),
    ReevThemeSpec(
      id: 'nord-light',
      nameEn: 'Nord Light',
      nameAr: 'نورد فاتح',
      dark: false,
      background: _c(0xECEFF4),
      panel: _c(0xF4F6FA),
      card: _c(0xFFFFFF),
      foreground: _c(0x2E3440),
      accent: _c(0x3F6A8F),
    ),
    ReevThemeSpec(
      id: 'teal-light',
      nameEn: 'Teal',
      nameAr: 'تركوازي',
      dark: false,
      background: _c(0xEEF9F9),
      panel: _c(0xF7FDFD),
      card: _c(0xFFFFFF),
      foreground: _c(0x0B2323),
      accent: _c(0x0F766E),
    ),
  ];

  static List<ReevThemeSpec> get all => [...dark, ...light];

  /// Spec for a persisted id; falls back to the default dark theme.
  static ReevThemeSpec byId(String? id) => all.firstWhere(
    (s) => s.id == (id == 'oled-black' ? 'oled' : id),
    orElse: () => dark.first,
  );

  /// Build a [ThemeData] for [spec].
  static ThemeData build(
    ReevThemeSpec spec, {
    double uiFontSize = 13,
    bool highContrast = false,
  }) => ReevTheme.buildFrom(
    brightness: spec.brightness,
    colors: highContrast
        ? spec.colors.highContrast(dark: spec.dark)
        : spec.colors,
    domain: spec.domain,
    terminal: spec.terminal,
    glass: spec.glass,
    uiFontSize: uiFontSize,
  );

  static ThemeData byIdTheme(
    String? id, {
    double uiFontSize = 13,
    bool highContrast = false,
  }) => build(byId(id), uiFontSize: uiFontSize, highContrast: highContrast);
}
