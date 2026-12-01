import 'package:material_ui/material_ui.dart';

/// Corner radii. Tailwind v4 defaults (not overridden in styles.css),
/// plus the mobile sheet radii from styles.css lines 3372-3385.
/// Design-system-foundations section 2.3.
class ReevShape extends ThemeExtension<ReevShape> {
  const ReevShape({
    this.xs = 2,
    this.sm = 4,
    this.md = 6,
    this.lg = 8,
    this.xl = 12,
    this.x2l = 16,
    this.x3l = 24,
    this.full = 9999,
    this.sheetCompact = 20,
    this.sheetCompactLarge = 24,
  });

  final double xs;
  final double sm;
  final double md;
  final double lg;
  final double xl;
  final double x2l;
  final double x3l;
  final double full;

  /// Bottom-sheet corner radius on compact screens (0.5 rem -> 20 dp variant).
  final double sheetCompact;

  /// Bottom-sheet corner radius on compact screens (1.5 rem variant).
  final double sheetCompactLarge;

  static const standard = ReevShape();

  BorderRadius get xsRadius => BorderRadius.circular(xs);
  BorderRadius get smRadius => BorderRadius.circular(sm);
  BorderRadius get mdRadius => BorderRadius.circular(md);
  BorderRadius get fullRadius => BorderRadius.circular(full);
  BorderRadius get lgRadius => BorderRadius.circular(lg);
  BorderRadius get xlRadius => BorderRadius.circular(xl);
  BorderRadius get x2lRadius => BorderRadius.circular(x2l);
  BorderRadius get x3lRadius => BorderRadius.circular(x3l);

  @override
  ReevShape copyWith({
    double? xs,
    double? sm,
    double? md,
    double? lg,
    double? xl,
    double? x2l,
    double? x3l,
    double? full,
    double? sheetCompact,
    double? sheetCompactLarge,
  }) => ReevShape(
    xs: xs ?? this.xs,
    sm: sm ?? this.sm,
    md: md ?? this.md,
    lg: lg ?? this.lg,
    xl: xl ?? this.xl,
    x2l: x2l ?? this.x2l,
    x3l: x3l ?? this.x3l,
    full: full ?? this.full,
    sheetCompact: sheetCompact ?? this.sheetCompact,
    sheetCompactLarge: sheetCompactLarge ?? this.sheetCompactLarge,
  );

  @override
  ReevShape lerp(ThemeExtension<ReevShape>? other, double t) {
    if (other is! ReevShape) return this;
    return t < 0.5 ? this : other;
  }
}
