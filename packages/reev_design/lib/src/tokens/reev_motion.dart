import 'package:material_ui/material_ui.dart';

/// Motion tokens. styles.css honours prefers-reduced-motion in ~20 places and
/// pauses animations when the document is hidden; the Flutter equivalents are
/// MediaQuery.disableAnimations and stopping tickers on AppLifecycleState.
/// Design-system-foundations section 2.7.
class ReevMotion extends ThemeExtension<ReevMotion> {
  const ReevMotion({
    this.fast = const Duration(milliseconds: 120),
    this.base = const Duration(milliseconds: 200),
    this.slow = const Duration(milliseconds: 320),
    this.curve = Curves.easeOutCubic,
    this.reduceMotion = false,
  });

  final Duration fast;
  final Duration base;
  final Duration slow;
  final Curve curve;

  /// When true, looping/entrance animations must be replaced by static states.
  final bool reduceMotion;

  static const standard = ReevMotion();

  /// Standard motion with the platform reduced-motion flag applied.
  static ReevMotion of(BuildContext context) {
    final ext = Theme.of(context).extension<ReevMotion>() ?? standard;
    final disabled = MediaQuery.maybeOf(context)?.disableAnimations ?? false;
    if (disabled == ext.reduceMotion) return ext;
    return ext.copyWith(reduceMotion: disabled);
  }

  Duration effective(Duration d) => reduceMotion ? Duration.zero : d;

  @override
  ReevMotion copyWith({
    Duration? fast,
    Duration? base,
    Duration? slow,
    Curve? curve,
    bool? reduceMotion,
  }) => ReevMotion(
    fast: fast ?? this.fast,
    base: base ?? this.base,
    slow: slow ?? this.slow,
    curve: curve ?? this.curve,
    reduceMotion: reduceMotion ?? this.reduceMotion,
  );

  @override
  ReevMotion lerp(ThemeExtension<ReevMotion>? other, double t) {
    if (other is! ReevMotion) return this;
    return t < 0.5 ? this : other;
  }
}
