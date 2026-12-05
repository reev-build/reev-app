import 'package:material_ui/material_ui.dart';

/// The lucide "brain" glyph, drawn on lucide's 24 grid with its stroke rules
/// (stroke 2, round caps and joins).
///
/// This is a copied vector path, not a new asset and not a font icon: the data
/// below is lucide v1.17.0 `brain`, the same path the session pane vendors for
/// its workflow chips
/// (packages/reev_session_pane/lib/src/widgets/workflow_timeline/lucide_icons.dart,
/// `LucideGlyph.brain`, where it was verified against the published SVG). It is
/// copied here because reev_composer is the lower package - reev_session_pane
/// depends on it, so reaching for the pane's copy would be a package cycle.
///
/// It replaces `Icons.psychology_outlined` in the composer's compact effort
/// control: the reference draws its compact thought control with lucide's
/// BrainIcon (chat-input-toolbar/ThoughtLevelCycleControl.tsx), and a Material
/// head in that spot reads as a different app.
///
/// It draws at 16dp on the same 24 grid the pill's cube glyph uses
/// (`_CubePainter`, same file), so the compact slot has one footprint whatever
/// glyph is in it: the pill's width is fixed by its 48dp hit target, and the
/// glyph inside must not be what makes the row jump.
class LucideBrainIcon extends StatelessWidget {
  const LucideBrainIcon({super.key, this.size = 16, this.color});

  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final c = color ?? IconTheme.of(context).color ?? const Color(0xFF000000);
    return CustomPaint(size: Size.square(size), painter: _BrainPainter(c));
  }
}

class _BrainPainter extends CustomPainter {
  const _BrainPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final path = Path()
      // lucide v1.17.0 brain (verified against the published SVG).
      ..moveTo(12, 18)
      ..lineTo(12, 5)
      ..moveTo(15, 13)
      ..arcToPoint(const Offset(12, 9),
          radius: const Radius.circular(4.17), clockwise: true)
      ..arcToPoint(const Offset(9, 13),
          radius: const Radius.circular(4.17), clockwise: true)
      ..moveTo(17.598, 6.5)
      ..arcToPoint(const Offset(12, 5),
          radius: const Radius.circular(3), largeArc: true, clockwise: false)
      ..arcToPoint(const Offset(6.402, 6.5),
          radius: const Radius.circular(3), largeArc: true, clockwise: false)
      ..moveTo(17.997, 5.125)
      ..arcToPoint(const Offset(20.523, 10.895),
          radius: const Radius.circular(4), clockwise: true)
      ..moveTo(18, 18)
      ..arcToPoint(const Offset(20, 10.536),
          radius: const Radius.circular(4), clockwise: false)
      ..moveTo(19.967, 17.483)
      ..arcToPoint(const Offset(12, 18),
          radius: const Radius.circular(4), largeArc: true, clockwise: true)
      ..arcToPoint(const Offset(4.033, 17.483),
          radius: const Radius.circular(4), largeArc: true, clockwise: true)
      ..moveTo(6, 18)
      ..arcToPoint(const Offset(4, 10.536),
          radius: const Radius.circular(4), clockwise: true)
      ..moveTo(6.003, 5.125)
      ..arcToPoint(const Offset(3.477, 10.895),
          radius: const Radius.circular(4), clockwise: false);
    canvas.drawPath(path, p);
  }

  @override
  bool shouldRepaint(_BrainPainter old) => old.color != color;
}
