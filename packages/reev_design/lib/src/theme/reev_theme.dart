import '../tokens/reev_high_contrast.dart';
import 'package:material_ui/material_ui.dart';

import '../tokens/reev_colors.dart';
import '../tokens/reev_domain_colors.dart';
import '../tokens/reev_terminal_colors.dart';
import '../tokens/reev_typography.dart';
import '../tokens/reev_shape.dart';
import '../tokens/reev_elevation.dart';
import '../tokens/reev_motion.dart';
import '../tokens/reev_layout.dart';
import '../tokens/reev_glass.dart';

/// The two shipped palettes plus system. Legacy web light/dark is NOT ported
/// (design-system-foundations 3.4). First-launch default is dark
/// (docs/ui/default-theme.md).
enum ReevThemeMode { zaiLight, zaiDark, system }

abstract final class ReevTheme {
  /// First-launch mode when nothing is persisted (web default is dark).
  static const defaultMode = ReevThemeMode.zaiDark;

  /// Same logical persistence key as the web app (`zcode-theme`); persisted
  /// values are normalised to zai-light/zai-dark, system picks by OS mode.
  static const persistenceKey = 'zcode-theme';

  static ThemeData zaiLight({
    double uiFontSize = 13,
    bool highContrast = false,
  }) => _build(
    brightness: Brightness.light,
    colors: highContrast
        ? ReevColors.zaiLight.highContrast(dark: false)
        : ReevColors.zaiLight,
    domain: ReevDomainColors.zaiLight,
    terminal: ReevTerminalColors.zaiLight,
    uiFontSize: uiFontSize,
    glass: ReevGlass.zaiLight,
  );

  static ThemeData zaiDark({
    double uiFontSize = 13,
    bool highContrast = false,
  }) => _build(
    brightness: Brightness.dark,
    colors: highContrast
        ? ReevColors.zaiDark.highContrast(dark: true)
        : ReevColors.zaiDark,
    domain: ReevDomainColors.zaiDark,
    terminal: ReevTerminalColors.zaiDark,
    uiFontSize: uiFontSize,
    glass: ReevGlass.zaiDark,
  );

  /// Resolve a mode against the OS brightness (web resolveTheme()).
  static ThemeData resolve(
    ReevThemeMode mode,
    Brightness platformBrightness, {
    double uiFontSize = 13,
  }) {
    switch (mode) {
      case ReevThemeMode.zaiLight:
        return zaiLight(uiFontSize: uiFontSize);
      case ReevThemeMode.zaiDark:
        return zaiDark(uiFontSize: uiFontSize);
      case ReevThemeMode.system:
        return platformBrightness == Brightness.dark
            ? zaiDark(uiFontSize: uiFontSize)
            : zaiLight(uiFontSize: uiFontSize);
    }
  }

  /// Public builder used by the theme library ([ReevThemes]).
  static ThemeData buildFrom({
    required Brightness brightness,
    required ReevColors colors,
    required ReevDomainColors domain,
    required ReevTerminalColors terminal,
    required double uiFontSize,
    required ReevGlass glass,
  }) => _build(
    brightness: brightness,
    colors: colors,
    domain: domain,
    terminal: terminal,
    uiFontSize: uiFontSize,
    glass: glass,
  );

  static ThemeData _build({
    required Brightness brightness,
    required ReevColors colors,
    required ReevDomainColors domain,
    required ReevTerminalColors terminal,
    required double uiFontSize,
    required ReevGlass glass,
  }) {
    final typography = uiFontSize == 14
        ? ReevTypography.fromUiFontSize(14)
        : ReevTypography.compact(uiFontSize);
    // Material 3 ColorScheme from the tokens so stock widgets look right;
    // REEV-specific names always come from the extensions, never ColorScheme.
    final scheme = ColorScheme(
      brightness: brightness,
      primary: colors.brand,
      onPrimary: colors.primaryForeground,
      secondary: colors.secondary,
      onSecondary: colors.foreground,
      error: colors.destructive,
      onError: colors.destructiveForeground,
      surface: colors.card,
      onSurface: colors.foreground,
      surfaceContainerHighest: colors.panel,
      outline: colors.border,
      outlineVariant: colors.borderHover,
      shadow: const Color(0xFF000000),
      inverseSurface: colors.foreground,
      onInverseSurface: colors.background,
      inversePrimary: colors.brand,
    );
    return ThemeData(
      useMaterial3: true,
      fontFamily: ReevTypography.sansFamily,
      package: ReevTypography.package,
      fontFamilyFallback: ReevTypography.sansFallback,
      brightness: brightness,
      colorScheme: scheme,
      scaffoldBackgroundColor: colors.background,
      cardColor: colors.card,
      dividerColor: colors.border,
      textTheme: typography.toTextTheme(),
      splashColor: colors.hover,
      highlightColor: colors.hover,
      extensions: [
        colors,
        domain,
        terminal,
        typography,
        ReevShape.standard,
        ReevElevation.standard,
        ReevMotion.standard,
        ReevLayout.standard,
        glass,
      ],
    );
  }
}

/// Token access. Widgets read `context.reev.colors.x`, never raw Color
/// literals (same rule as the web: components use semantic tokens only).
extension ReevContext on BuildContext {
  ReevColors get colors => Theme.of(this).extension<ReevColors>()!;
  ReevDomainColors get domainColors =>
      Theme.of(this).extension<ReevDomainColors>()!;
  ReevTerminalColors get terminalColors =>
      Theme.of(this).extension<ReevTerminalColors>()!;
  ReevTypography get typography => Theme.of(this).extension<ReevTypography>()!;
  ReevShape get shape =>
      Theme.of(this).extension<ReevShape>() ?? ReevShape.standard;
  ReevElevation get elevation =>
      Theme.of(this).extension<ReevElevation>() ?? ReevElevation.standard;
  ReevMotion get motion => ReevMotion.of(this);
  ReevLayout get layout =>
      Theme.of(this).extension<ReevLayout>() ?? ReevLayout.standard;
  ReevGlass get glass => Theme.of(this).extension<ReevGlass>()!;
}
