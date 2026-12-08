import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_glass.dart';
import '../tokens/reev_spacing.dart';

/// FakeGlass: the default glass surface. Translucent tint, top highlight,
/// 1px light border, NO BackdropFilter (blur budget: real blur only on the
/// floating header/nav). Use for cards, sheets, popovers, docked panels.
class ReevFakeGlass extends StatelessWidget {
  const ReevFakeGlass({
    super.key,
    required this.child,
    this.borderRadius,
    this.padding,
    this.borderColor,
  });

  final Widget child;
  final BorderRadius? borderRadius;
  final EdgeInsetsGeometry? padding;

  /// Replaces the glass surface's hairline. The composer passes the focused
  /// input border here while its field has focus (report row 44), the way the
  /// reference's `focus-within:!border-input-border-focused` moves the card's
  /// border. Width is unchanged, so focus moves no layout.
  final Color? borderColor;

  @override
  Widget build(BuildContext context) {
    final glass = context.glass;
    final shape = context.shape;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final radius = borderRadius ?? shape.x2lRadius;
    return RepaintBoundary(
      child: Container(
        padding: padding,
        decoration: BoxDecoration(
          borderRadius: radius,
          border: Border.all(color: borderColor ?? glass.surfaceBorder),
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              glass.surfaceFill(highContrast),
              glass.surfaceFill(highContrast),
            ],
          ),
        ),
        foregroundDecoration: BoxDecoration(
          borderRadius: radius,
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: const Alignment(0, 0.08),
            colors: [
              glass.surfaceHighlight,
              glass.surfaceHighlight.withValues(alpha: 0),
            ],
          ),
        ),
        child: child,
      ),
    );
  }
}

/// FloatingGlassHeader: the ONE real-blur layer on screen. Floats in a Stack
/// over the page; the page pads its content by [ReevGlass.headerSpace] plus
/// the top safe-area inset. Single BackdropFilter clipped to the pill,
/// RepaintBoundary, sigma capped by [ReevGlass.maxBlurSigma]. Drops to the
/// opaque tint under highContrast (a11y rule 12 / reduced transparency).
///
/// Children are flat: buttons inside render transparent, never their own
/// blur or background (otlobx .oxh rule).
class ReevGlassHeader extends StatelessWidget {
  const ReevGlassHeader({
    super.key,
    this.title,
    this.leading,
    this.trailing = const [],
    this.blurSigma,
  });

  final Widget? title;
  final Widget? leading;
  final List<Widget> trailing;
  final double? blurSigma;

  @override
  Widget build(BuildContext context) {
    final glass = context.glass;
    final typography = context.typography;
    final colors = context.colors;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final sigma = glass.clampSigma(blurSigma ?? glass.blurSigma);
    final topInset = MediaQuery.viewPaddingOf(context).top;

    final bar = Container(
      constraints: BoxConstraints(minHeight: glass.headerHeight),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 6,
        vertical: 6,
      ),
      decoration: BoxDecoration(
        color: glass.headerFill(highContrast),
        borderRadius: BorderRadius.circular(glass.headerRadius),
        border: Border.all(color: glass.headerBorder),
      ),
      foregroundDecoration: BoxDecoration(
        borderRadius: BorderRadius.circular(glass.headerRadius),
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: const Alignment(0, 0.10),
          colors: [
            glass.headerHighlight,
            glass.headerHighlight.withValues(alpha: 0),
          ],
        ),
      ),
      child: Row(
        children: [
          ?leading,
          if (title != null)
            Expanded(
              child: DefaultTextStyle(
                style: typography.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w700,
                  height: 1.3,
                ),
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                child: title!,
              ),
            )
          else
            const Spacer(),
          ...trailing,
        ],
      ),
    );

    return PositionedDirectional(
      top: topInset + glass.headerTop,
      start: glass.headerGap,
      end: glass.headerGap,
      child: RepaintBoundary(
        child: ReevOutsideShadow(
          radius: BorderRadius.circular(glass.headerRadius),
          shadows: glass.headerShadow,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(glass.headerRadius),
            child: highContrast
                ? bar
                : BackdropFilter(
                    filter: ImageFilter.blur(sigmaX: sigma, sigmaY: sigma),
                    child: bar,
                  ),
          ),
        ),
      ),
    );
  }
}

/// Paints [shadows] ONLY outside [radius]-rounded child bounds. A plain
/// BoxShadow is also drawn under the shape, so on a translucent glass pill
/// it shows through as a grey cast (the light-mode "heavy grey header").
class ReevOutsideShadow extends StatelessWidget {
  const ReevOutsideShadow({
    super.key,
    required this.radius,
    required this.shadows,
    required this.child,
  });
  final BorderRadius radius;
  final List<BoxShadow> shadows;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(
          child: IgnorePointer(
            child: ClipPath(
              clipper: _OutsideClipper(radius),
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: radius,
                  boxShadow: shadows,
                ),
              ),
            ),
          ),
        ),
        child,
      ],
    );
  }
}

class _OutsideClipper extends CustomClipper<Path> {
  _OutsideClipper(this.radius);
  final BorderRadius radius;

  @override
  Path getClip(Size size) => Path()
    ..fillType = PathFillType.evenOdd
    ..addRect((Offset.zero & size).inflate(80))
    ..addRRect(radius.toRRect(Offset.zero & size));

  @override
  bool shouldReclip(_OutsideClipper old) => old.radius != radius;
}

/// Header icon button: 48dp target, transparent (flat inside the glass bar).
class ReevGlassHeaderButton extends StatelessWidget {
  const ReevGlassHeaderButton({
    super.key,
    required this.icon,
    required this.tooltip,
    this.onPressed,
  });

  final IconData icon;
  final String tooltip;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final shape = context.shape;
    return Semantics(
      button: true,
      label: tooltip,
      child: Material(
        color: const Color(0x00000000),
        child: InkWell(
          onTap: onPressed,
          borderRadius: shape.fullRadius,
          hoverColor: colors.hover,
          child: SizedBox(
            width: ReevSpacing.minTouchTarget,
            height: ReevSpacing.minTouchTarget,
            child: Icon(icon, size: 20, color: colors.foreground),
          ),
        ),
      ),
    );
  }
}
