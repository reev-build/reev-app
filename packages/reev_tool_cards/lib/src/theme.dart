import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Card colours come from the shared design system (ReevColors / ReevTerminalColors).
/// ToolCardTheme stays as an optional override hook for tests and previews.
class ToolCardTheme extends InheritedWidget {
  final ToolCardColors colors;
  const ToolCardTheme({super.key, required this.colors, required super.child});
  static ToolCardColors of(BuildContext c) =>
      c.dependOnInheritedWidgetOfExactType<ToolCardTheme>()?.colors ??
      ToolCardColors.from(
        c.colors,
        c.terminalColors,
        brightness: Theme.of(c).brightness,
      );
  @override
  bool updateShouldNotify(ToolCardTheme oldWidget) =>
      oldWidget.colors != colors;
}

class ToolCardColors {
  final Color foreground,
      secondary,
      subtle,
      subtlest,
      panel,
      surface,
      card,
      border,
      success,
      destructive,
      warning,
      progress,
      diffAdd,
      diffDel,
      codeBg;

  /// The ambient brightness. A card that paints a semantic colour (a subagent
  /// name is 700 on light and 300 on dark) picks the shade from here, so the
  /// widget never has to look the theme up itself. Light by default: a preview
  /// or test that builds colours by hand keeps working unchanged.
  final Brightness brightness;
  const ToolCardColors({
    required this.foreground,
    required this.secondary,
    required this.subtle,
    required this.subtlest,
    required this.panel,
    required this.surface,
    required this.card,
    required this.border,
    required this.success,
    required this.destructive,
    required this.warning,
    required this.progress,
    required this.diffAdd,
    required this.diffDel,
    required this.codeBg,
    this.brightness = Brightness.light,
  });
  factory ToolCardColors.from(
    ReevColors c,
    ReevTerminalColors t, {
    Brightness brightness = Brightness.light,
  }) => ToolCardColors(
    foreground: c.foreground,
    secondary: c.secondary,
    subtle: c.foregroundSubtle,
    subtlest: c.foregroundSubtlest,
    panel: c.panel,
    surface: c.surface,
    card: c.card,
    border: c.border,
    success: c.success,
    destructive: c.destructive,
    warning: c.warning,
    progress: c.progressSurfaceForeground,
    diffAdd: c.diffAdded.withValues(alpha: 0.22),
    diffDel: c.diffRemoved.withValues(alpha: 0.22),
    codeBg: c.markdownInlineCode.withValues(alpha: 0.35),
    brightness: brightness,
  );
}
