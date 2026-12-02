import 'package:material_ui/material_ui.dart';

/// UI type scale, computed from one user-scalable base size
/// (web `--ui-font-size: 14px`; every size derives from it).
/// Design-system-foundations section 2.1 and 2.2.
///
/// Combines with the OS text scaler (applied by [ThemeData] via
/// `MediaQuery.textScaler`), it does not replace it. Line heights stay at
/// or above ~1.35 on body sizes so Arabic descenders never clip (rule 6.8).
class ReevTypography extends ThemeExtension<ReevTypography> {
  const ReevTypography({
    required this.uiFontSize,
    required this.settingsTitleLg,
    required this.settingsTitle,
    required this.xl,
    required this.lg,
    required this.base,
    required this.caption,
    required this.sm,
    required this.xs,
    required this.x2s,
    required this.mobileInputSafe,
    required this.monoBase,
  });

  /// The base size the whole scale derives from. Default 14.
  final double uiFontSize;
  final TextStyle settingsTitleLg;
  final TextStyle settingsTitle;
  final TextStyle xl;
  final TextStyle lg;
  final TextStyle base;
  final TextStyle caption;
  final TextStyle sm;
  final TextStyle xs;

  /// Workflow-graph axis labels only, never content.
  final TextStyle x2s;

  /// Fixed 16 px so iOS/Android never auto-zoom the composer (web: mobile-input-safe).
  final TextStyle mobileInputSafe;

  /// Monospace body text at the base size (terminal, code, diffs).
  final TextStyle monoBase;

  /// Bundled Latin UI face (variable wght; see pubspec fonts).
  static const sansFamily = 'Noto Sans';

  /// Fonts are declared in THIS package's pubspec, so at runtime Flutter
  /// registers them as `packages/reev_design/<family>`. Every TextStyle made
  /// here passes `package:` so the prefix is applied to the family and to the
  /// fallback list. Apps do NOT need to redeclare the fonts.
  static const package = 'reev_design';

  /// Sans fallback chain: bundled Arabic faces next (per-glyph bidi fallback
  /// inside Latin runs), then system CJK as a last resort. Android system
  /// fonts are deliberately not relied on.
  static const sansFallback = <String>[
    'Noto Sans Arabic',
    'Noto Kufi Arabic',
    'Noto Sans Symbols',
  ];

  /// 'monospace' is registered in pubspec as bundled Noto Sans Mono, so every
  /// monospace call site (tool cards, terminal, code) uses the bundle.
  static const monoFamily = 'monospace';
  static const monoFallback = <String>[
    'Noto Sans Arabic',
    'Noto Sans',
    'Noto Sans Symbols',
  ];

  /// `--tracking-wf-label: 0.09em` for uppercase mono micro-labels.
  static double wfLabelTracking(double fontSize) => 0.09 * fontSize;

  /// Compact scale (app-wide compact density).
  /// Base 13, smaller steps: caption 12, sm 11.5, xs 10.5, lg 14, xl 16,
  /// settings titles 20/24. Same families, weights and line heights as
  /// [ReevTypography.fromUiFontSize]; this is the app default.
  factory ReevTypography.compact([double uiFontSize = 13]) =>
      ReevTypography.fromUiFontSize(uiFontSize, compact: true);

  factory ReevTypography.fromUiFontSize(
    double uiFontSize, {
    bool compact = false,
  }) {
    TextStyle at(
      double size, {
      double height = 1.4,
      FontWeight weight = FontWeight.w400,
    }) => TextStyle(
      fontFamily: sansFamily,
      package: package,
      fontSize: size,
      height: height,
      fontWeight: weight,
      fontFamilyFallback: sansFallback,
      leadingDistribution: TextLeadingDistribution.even,
      // Explicit 0: ThemeData merges M3 default tracking (0.15-0.5) into any
      // null slot, and nonzero letterSpacing disables Arabic letter joining.
      letterSpacing: 0,
    );
    return ReevTypography(
      uiFontSize: uiFontSize,
      settingsTitleLg: at(
        uiFontSize + (compact ? 11 : 16),
        height: 1.2,
        weight: FontWeight.w600,
      ),
      settingsTitle: at(
        uiFontSize + (compact ? 7 : 10),
        height: 4 / 3,
        weight: FontWeight.w600,
      ),
      xl: at(
        uiFontSize + (compact ? 3 : 4),
        height: 1.35,
        weight: FontWeight.w600,
      ),
      lg: at(
        uiFontSize + (compact ? 1 : 2),
        height: 1.35,
        weight: FontWeight.w500,
      ),
      base: at(uiFontSize),
      caption: at(uiFontSize - 1),
      sm: at(uiFontSize - (compact ? 1.5 : 2)),
      xs: at(uiFontSize - (compact ? 2.5 : 4), height: 1.3),
      x2s: at(uiFontSize - 5, height: 1.3),
      mobileInputSafe: at(16),
      monoBase: TextStyle(
        fontSize: uiFontSize,
        height: 1.45,
        letterSpacing: 0,
        fontFamily: monoFamily,
        package: package,
        fontFamilyFallback: monoFallback,
        leadingDistribution: TextLeadingDistribution.even,
      ),
    );
  }

  static const standard = ReevTypography.placeholder();

  const ReevTypography.placeholder()
    : uiFontSize = 14,
      settingsTitleLg = const TextStyle(),
      settingsTitle = const TextStyle(),
      xl = const TextStyle(),
      lg = const TextStyle(),
      base = const TextStyle(),
      caption = const TextStyle(),
      sm = const TextStyle(),
      xs = const TextStyle(),
      x2s = const TextStyle(),
      mobileInputSafe = const TextStyle(),
      monoBase = const TextStyle();

  /// A Material [TextTheme] for stock widgets, mapped from the scale.
  TextTheme toTextTheme() => TextTheme(
    headlineMedium: settingsTitleLg,
    titleLarge: settingsTitle,
    titleMedium: xl,
    titleSmall: lg,
    bodyLarge: base,
    bodyMedium: base,
    bodySmall: caption,
    labelLarge: sm,
    labelSmall: xs,
  );

  @override
  ReevTypography copyWith({
    double? uiFontSize,
    TextStyle? settingsTitleLg,
    TextStyle? settingsTitle,
    TextStyle? xl,
    TextStyle? lg,
    TextStyle? base,
    TextStyle? caption,
    TextStyle? sm,
    TextStyle? xs,
    TextStyle? x2s,
    TextStyle? mobileInputSafe,
    TextStyle? monoBase,
  }) => ReevTypography(
    uiFontSize: uiFontSize ?? this.uiFontSize,
    settingsTitleLg: settingsTitleLg ?? this.settingsTitleLg,
    settingsTitle: settingsTitle ?? this.settingsTitle,
    xl: xl ?? this.xl,
    lg: lg ?? this.lg,
    base: base ?? this.base,
    caption: caption ?? this.caption,
    sm: sm ?? this.sm,
    xs: xs ?? this.xs,
    x2s: x2s ?? this.x2s,
    mobileInputSafe: mobileInputSafe ?? this.mobileInputSafe,
    monoBase: monoBase ?? this.monoBase,
  );

  @override
  ReevTypography lerp(ThemeExtension<ReevTypography>? other, double t) {
    if (other is! ReevTypography) return this;
    return copyWith(
      uiFontSize: t < 0.5 ? uiFontSize : other.uiFontSize,
      settingsTitleLg: TextStyle.lerp(
        settingsTitleLg,
        other.settingsTitleLg,
        t,
      ),
      settingsTitle: TextStyle.lerp(settingsTitle, other.settingsTitle, t),
      xl: TextStyle.lerp(xl, other.xl, t),
      lg: TextStyle.lerp(lg, other.lg, t),
      base: TextStyle.lerp(base, other.base, t),
      caption: TextStyle.lerp(caption, other.caption, t),
      sm: TextStyle.lerp(sm, other.sm, t),
      xs: TextStyle.lerp(xs, other.xs, t),
      x2s: TextStyle.lerp(x2s, other.x2s, t),
      mobileInputSafe: TextStyle.lerp(
        mobileInputSafe,
        other.mobileInputSafe,
        t,
      ),
      monoBase: TextStyle.lerp(monoBase, other.monoBase, t),
    );
  }
}
