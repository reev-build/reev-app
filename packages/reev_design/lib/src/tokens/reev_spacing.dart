/// Spacing on the 4 px grid (Tailwind default: 1 unit = 0.25 rem = 4 px).
/// Design-system-foundations section 2.5.
abstract final class ReevSpacing {
  static const double unit = 4;
  static const double s0 = 0;
  static const double s1 = 4;
  static const double s2 = 8;
  static const double s3 = 12;
  static const double s4 = 16;
  static const double s5 = 20;
  static const double s6 = 24;
  static const double s8 = 32;
  static const double s10 = 40;
  static const double s12 = 48;
  static const double s16 = 64;

  /// Minimum touch target (accessibility rule 1).
  static const double minTouchTarget = 48;

  /// Original-app floor for list/menu rows (min-h-11) and folder rows (min-h-12).
  static const double minTapTarget = 44;
  static const double folderRowHeight = 48;

  /// Minimum spacing between adjacent touch targets.
  static const double minTargetGap = 8;
}
