import 'package:material_ui/material_ui.dart';

/// Layout tokens: compact breakpoint and safe-area helpers.
/// Design-system-foundations section 2.6.
class ReevLayout extends ThemeExtension<ReevLayout> {
  const ReevLayout({this.compactBreakpoint = 768});

  /// Web: `max-width: 767px` is mobile mode. Compact < 768 logical px.
  final double compactBreakpoint;

  static const standard = ReevLayout();

  static bool isCompact(BuildContext context) {
    final ext = Theme.of(context).extension<ReevLayout>() ?? standard;
    return MediaQuery.sizeOf(context).width < ext.compactBreakpoint;
  }

  /// Web `--safe-area-top/bottom: env(safe-area-inset-*)`.
  static EdgeInsets viewPaddingOf(BuildContext context) =>
      MediaQuery.viewPaddingOf(context);

  @override
  ReevLayout copyWith({double? compactBreakpoint}) => ReevLayout(
    compactBreakpoint: compactBreakpoint ?? this.compactBreakpoint,
  );

  @override
  ReevLayout lerp(ThemeExtension<ReevLayout>? other, double t) {
    if (other is! ReevLayout) return this;
    return t < 0.5 ? this : other;
  }
}
