import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../logic/status_dots.dart';

/// Resolves a lamp's colour role against the theme.
Color lampRoleColor(BuildContext context, LampColorRole role) => switch (role) {
      LampColorRole.success => context.colors.success,
      LampColorRole.destructive => context.colors.destructive,
      LampColorRole.warning => context.colors.warning,
      LampColorRole.foregroundSubtlest => context.colors.foregroundSubtlest,
    };

/// Paints one LampSpec as a [size]-square widget (station lamps are 10).
/// Shape mapping (stationLampClass in the original): solid dot, solid dot
/// with a 2px halo at 30% (failed), 1.5px empty ring (pending), 1.5px dashed
/// ring (an open / waiting hole). Motion: `pulsing` is animate-pulse
/// (opacity 1 → 0.5, 2s, off under reduced motion); `steadyGlow` is a
/// constant 3px glow, never pulsing.
class StatusLamp extends StatelessWidget {
  const StatusLamp({super.key, required this.spec, this.size = 10});

  final LampSpec spec;
  final double size;

  @override
  Widget build(BuildContext context) {
    final color = lampRoleColor(context, spec.colorRole);
    if (spec.shape == LampShape.dashedRing) {
      return CustomPaint(
        size: Size.square(size),
        painter: _DashedRingPainter(color, 1.5),
      );
    }
    Widget dot = Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: spec.shape == LampShape.ring ? null : color,
        border: spec.shape == LampShape.ring
            ? Border.all(color: color, width: 1.5)
            : null,
        boxShadow: [
          if (spec.shape == LampShape.halo)
            BoxShadow(color: color.withValues(alpha: .3), spreadRadius: 2),
          if (spec.steadyGlow) BoxShadow(color: color, blurRadius: 3),
        ],
      ),
    );
    if (spec.pulsing && !MediaQuery.disableAnimationsOf(context)) {
      dot = _Pulsing(child: dot);
    }
    return SizedBox.square(dimension: size, child: Center(child: dot));
  }
}

/// Tailwind animate-pulse: opacity 1 → 0.5 → 1, 2s, ease-in-out, infinite.
class _Pulsing extends StatefulWidget {
  const _Pulsing({required this.child});
  final Widget child;

  @override
  State<_Pulsing> createState() => _PulsingState();
}

class _PulsingState extends State<_Pulsing>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 2),
  )..repeat(reverse: true);

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => FadeTransition(
        opacity: Tween<double>(begin: 1, end: .5)
            .animate(CurvedAnimation(parent: _c, curve: Curves.easeInOut)),
        child: widget.child,
      );
}

/// The 1.5px dashed ring of an open / waiting hole (wf-dash in the workflow
/// CSS): 2.4px dash, 1.8px gap.
class _DashedRingPainter extends CustomPainter {
  _DashedRingPainter(this.color, this.width);
  final Color color;
  final double width;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = width;
    final circle = Path()..addOval((Offset.zero & size).deflate(width / 2));
    final dashed = Path();
    for (final metric in circle.computeMetrics()) {
      var start = 0.0;
      while (start < metric.length) {
        final end = (start + 2.4).clamp(0.0, metric.length);
        dashed.addPath(metric.extractPath(start, end), Offset.zero);
        start = end + 1.8;
      }
    }
    canvas.drawPath(dashed, paint);
  }

  @override
  bool shouldRepaint(_DashedRingPainter old) =>
      old.color != color || old.width != width;
}
