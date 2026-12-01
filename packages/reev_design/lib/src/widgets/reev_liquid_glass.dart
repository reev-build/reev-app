import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import 'reev_glass.dart';

/// Liquid Glass surface in the neutral palette of the current theme.
///
/// Layers (all cheap): a near-opaque fill ([ReevGlass.underlayAlpha], so text
/// behind never ghosts through), a whisper neutral sheen, a hairline border
/// and an inner specular rim (light at the top-start corner, fading), plus
/// an outside-only soft shadow when [elevated]. Real blur is OPT-IN via
/// [blur] and is capped by [ReevGlass.maxBlurSigma]; use it only for the
/// floating header, nav and floating controls. Under highContrast every fill
/// is opaque and blur is off. [solid] draws the theme card color instead of
/// glass fill, for message content (rim and shadow stay).
class ReevLiquidGlass extends StatelessWidget {
  const ReevLiquidGlass({
    super.key,
    required this.child,
    this.borderRadius,
    this.padding,
    this.blur = false,
    this.elevated = true,
    this.solid = false,
  });

  final Widget child;
  final BorderRadius? borderRadius;
  final EdgeInsetsGeometry? padding;
  final bool blur;
  final bool elevated;
  final bool solid;

  @override
  Widget build(BuildContext context) {
    final glass = context.glass;
    final colors = context.colors;
    final hc = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final radius = borderRadius ?? context.shape.x2lRadius;
    final useBlur = blur && !hc;
    final Color fill = solid
        ? colors.card
        : useBlur
        ? glass.surfaceTint.withValues(alpha: glass.liquidBlurFillAlpha)
        : glass.surfaceFill(hc);
    // BoxDecoration paints a gradient INSTEAD of its color, so the opaque
    // fill and the sheen are separate layers.
    Widget body = DecoratedBox(
      decoration: BoxDecoration(borderRadius: radius, color: fill),
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: radius,
          gradient: hc
              ? null
              : LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [glass.sheenTop, glass.sheenBottom],
                ),
        ),
        child: Padding(padding: padding ?? EdgeInsets.zero, child: child),
      ),
    );
    body = CustomPaint(
      foregroundPainter: _RimPainter(
        radius: radius,
        hairline: glass.surfaceBorder,
        light: glass.rimLight,
        dim: glass.rimDim,
        dir: Directionality.of(context),
      ),
      child: body,
    );
    if (useBlur) {
      final sigma = glass.clampSigma(glass.blurSigma);
      body = ClipRRect(
        borderRadius: radius,
        child: BackdropFilter(
          filter: ImageFilter.blur(sigmaX: sigma, sigmaY: sigma),
          child: body,
        ),
      );
    }
    if (elevated) {
      body = ReevOutsideShadow(
        radius: radius,
        shadows: glass.liquidShadow,
        child: body,
      );
    }
    return RepaintBoundary(child: body);
  }
}

class _RimPainter extends CustomPainter {
  _RimPainter({
    required this.radius,
    required this.hairline,
    required this.light,
    required this.dim,
    required this.dir,
  });
  final TextDirection dir;
  final BorderRadius radius;
  final Color hairline;
  final Color light;
  final Color dim;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final outer = radius.toRRect(rect).deflate(0.5);
    canvas.drawRRect(
      outer,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..color = hairline,
    );
    final inner = radius.toRRect(rect).deflate(1.5);
    canvas.drawRRect(
      inner,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..shader = LinearGradient(
          begin: AlignmentDirectional.topStart.resolve(dir),
          end: AlignmentDirectional.bottomEnd.resolve(dir),
          colors: [
            light,
            dim,
            light.withValues(alpha: light.a * 0.35),
          ],
          stops: const [0, 0.55, 1],
        ).createShader(rect),
    );
  }

  @override
  bool shouldRepaint(_RimPainter o) =>
      o.radius != radius ||
      o.hairline != hairline ||
      o.light != light ||
      o.dim != dim ||
      o.dir != dir;
}
