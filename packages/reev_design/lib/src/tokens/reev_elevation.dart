import 'package:material_ui/material_ui.dart';

/// Shadows. Tailwind v4 defaults for sm/md/lg (no custom shadow tokens in
/// styles.css), plus the custom effects found there: status focus rings,
/// brand glow, mobile FAB shadow. Design-system-foundations section 2.4.
class ReevElevation extends ThemeExtension<ReevElevation> {
  const ReevElevation({this.sm = _sm, this.md = _md, this.lg = _lg});

  final List<BoxShadow> sm;
  final List<BoxShadow> md;
  final List<BoxShadow> lg;

  static const _sm = [
    BoxShadow(color: Color(0x19000000), offset: Offset(0, 1), blurRadius: 3),
    BoxShadow(
      color: Color(0x19000000),
      offset: Offset(0, 1),
      blurRadius: 2,
      spreadRadius: -1,
    ),
  ];
  static const _md = [
    BoxShadow(
      color: Color(0x19000000),
      offset: Offset(0, 4),
      blurRadius: 6,
      spreadRadius: -1,
    ),
    BoxShadow(
      color: Color(0x19000000),
      offset: Offset(0, 2),
      blurRadius: 4,
      spreadRadius: -2,
    ),
  ];
  static const _lg = [
    BoxShadow(
      color: Color(0x19000000),
      offset: Offset(0, 10),
      blurRadius: 15,
      spreadRadius: -3,
    ),
    BoxShadow(
      color: Color(0x19000000),
      offset: Offset(0, 4),
      blurRadius: 6,
      spreadRadius: -4,
    ),
  ];

  static const standard = ReevElevation();

  /// Web: `0 0 0 3px color-mix(<status> 18%, transparent)`.
  static List<BoxShadow> focusRing(Color color) => [
    BoxShadow(color: color.withValues(alpha: 0.18), spreadRadius: 3),
  ];

  /// Web: `drop-shadow(0 0 6px brand)` on the logo.
  static List<BoxShadow> brandGlow(Color brand) => [
    BoxShadow(color: brand.withValues(alpha: 0.24), blurRadius: 8),
  ];

  /// Web: mobile FAB `0 6px 16px brand 24%` (styles.css line 3405).
  static List<BoxShadow> fab(Color brand) => [
    BoxShadow(
      color: brand.withValues(alpha: 0.24),
      offset: const Offset(0, 6),
      blurRadius: 16,
    ),
  ];

  @override
  ReevElevation copyWith({
    List<BoxShadow>? sm,
    List<BoxShadow>? md,
    List<BoxShadow>? lg,
  }) => ReevElevation(sm: sm ?? this.sm, md: md ?? this.md, lg: lg ?? this.lg);

  @override
  ReevElevation lerp(ThemeExtension<ReevElevation>? other, double t) {
    if (other is! ReevElevation) return this;
    return t < 0.5 ? this : other;
  }
}
