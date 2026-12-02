import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';

/// The REEV panda mascot, drawn from the same geometry as
/// assets/brand/reev_panda.svg (the single source of truth for exports).
///
/// Set [monochrome] to render the silhouette in one color (themed icons,
/// tinted states). [breathing] adds a gentle 3% scale loop; it stops under
/// reduced motion.
class ReevPanda extends StatefulWidget {
  const ReevPanda({
    super.key,
    this.size = 96,
    this.face,
    this.base,
    this.monochrome,
    this.breathing = false,
  });

  final double size;

  /// Face fill. Defaults to the light face from the SVG source.
  final Color? face;

  /// Ears, eye patches, nose and mouth. Defaults to the SVG dark.
  final Color? base;

  /// When set, renders the silhouette only, in this color.
  final Color? monochrome;

  final bool breathing;

  @override
  State<ReevPanda> createState() => _ReevPandaState();
}

class _ReevPandaState extends State<ReevPanda>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c;

  @override
  void initState() {
    super.initState();
    _c = AnimationController(vsync: this, duration: ReevMotion.breatheD);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (widget.breathing && !context.motion.reduceMotion) {
      _c.repeat(reverse: true);
    } else {
      _c.stop();
      _c.value = 0;
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final painter = _PandaPainter(
      face: widget.face ?? const Color(0xFFF7F8FA),
      base: widget.base ?? const Color(0xFF1A1D21),
      monochrome: widget.monochrome,
    );
    Widget child = CustomPaint(
      size: Size.square(widget.size),
      painter: painter,
    );
    if (widget.breathing) {
      child = AnimatedBuilder(
        animation: _c,
        child: child,
        builder: (context, c) =>
            Transform.scale(scale: 1 + 0.03 * _c.value, child: c),
      );
    }
    return Semantics(
      image: true,
      label: 'REEV panda',
      child: ExcludeSemantics(child: child),
    );
  }
}

/// Paints the panda in the SVG's 96x96 coordinate space.
class _PandaPainter extends CustomPainter {
  const _PandaPainter({
    required this.face,
    required this.base,
    this.monochrome,
  });

  final Color face;
  final Color base;
  final Color? monochrome;

  static const double _k = 96;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    canvas.scale(size.width / _k, size.height / _k);
    final mono = monochrome;
    final basePaint = Paint()..color = mono ?? base;
    // Ears.
    canvas.drawCircle(const Offset(27, 27), 13, basePaint);
    canvas.drawCircle(const Offset(69, 27), 13, basePaint);
    // Face.
    canvas.drawCircle(const Offset(48, 54), 30, Paint()..color = mono ?? face);
    if (mono == null) {
      // Eye patches.
      canvas.save();
      canvas.translate(36.5, 52);
      canvas.rotate(-18 * 3.14159265 / 180);
      canvas.drawOval(
        Rect.fromCenter(center: Offset.zero, width: 15, height: 19),
        basePaint,
      );
      canvas.restore();
      canvas.save();
      canvas.translate(59.5, 52);
      canvas.rotate(18 * 3.14159265 / 180);
      canvas.drawOval(
        Rect.fromCenter(center: Offset.zero, width: 15, height: 19),
        basePaint,
      );
      canvas.restore();
      // Eyes.
      final eyePaint = Paint()..color = face;
      canvas.drawCircle(const Offset(37.5, 50), 2.8, eyePaint);
      canvas.drawCircle(const Offset(58.5, 50), 2.8, eyePaint);
      // Nose.
      canvas.drawOval(
        Rect.fromCenter(center: const Offset(48, 63), width: 8.8, height: 6.4),
        basePaint,
      );
      // Mouth.
      final mouth = Paint()
        ..color = base
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.8
        ..strokeCap = StrokeCap.round;
      canvas.drawArc(
        const Rect.fromLTWH(41, 63.5, 7, 6.7),
        0.35,
        1.9,
        false,
        mouth,
      );
      canvas.drawArc(
        const Rect.fromLTWH(48, 63.5, 7, 6.7),
        3.14159265 - 0.35 - 1.9,
        1.9,
        false,
        mouth,
      );
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_PandaPainter old) =>
      old.face != face || old.base != base || old.monochrome != monochrome;
}
