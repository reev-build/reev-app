import 'package:material_ui/material_ui.dart';

/// Motion tokens. styles.css honours prefers-reduced-motion in ~20 places and
/// pauses animations when the document is hidden; the Flutter equivalents are
/// MediaQuery.disableAnimations and stopping tickers on AppLifecycleState.
/// Design-system-foundations section 2.7.
class ReevMotion extends ThemeExtension<ReevMotion> {
  /// The only duration/curve literals in the design system. Widgets read
  /// these (or the instance fields); the token lint flags raw ones.
  static const fastD = Duration(milliseconds: 120);
  static const baseD = Duration(milliseconds: 200);
  static const slowD = Duration(milliseconds: 320);
  static const pageD = Duration(milliseconds: 260);

  /// Looping animations (stopped under reduced motion).
  static const pulseD = Duration(milliseconds: 1200);
  static const shimmerD = Duration(milliseconds: 1400);
  static const breatheD = Duration(milliseconds: 1500);
  static const flowD = Duration(milliseconds: 3600);
  static const curveOut = Curves.easeOutCubic;
  static const curveIn = Curves.easeInCubic;

  const ReevMotion({
    this.fast = fastD,
    this.base = baseD,
    this.slow = slowD,
    this.curve = curveOut,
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

  /// Standard motion with the platform reduced-motion flag applied.
  ///
  /// WARNING: Duration.zero here means "no animation", not "animate instantly".
  /// Do not hand it straight to AnimatedSize/AnimatedContainer/AnimatedSwitcher:
  /// a zero-duration AnimatedSize re-dirties itself inside its own
  /// performLayout and throws "A RenderAnimatedSize was mutated in its own
  /// performLayout implementation", which turns a reduced-motion branch into a
  /// red screen (found in reev_tool_cards' turn group, Dec 6). Branch instead:
  /// if the effective duration is zero, return the target child directly and
  /// skip the implicit-animation widget entirely.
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
