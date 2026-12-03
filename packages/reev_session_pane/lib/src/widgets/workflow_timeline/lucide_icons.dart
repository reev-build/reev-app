import 'package:material_ui/material_ui.dart';

/// The lucide glyphs the workflow widgets use, drawn on the same 24 grid as
/// the originals (stroke 2, round caps and joins; lucide 0.469 path data,
/// verified against the published SVGs). PaneGlyphPainter in pane_header.dart
/// is the precedent for drawing instead of depending on an icon font.
enum LucideGlyph {
  circleCheck,
  circleX,
  circleHelp,
  loaderCircle,
  arrowUpRight,
  terminal,
  repeat2,
  pen,
  chevronDown,
  workflow,
  maximize2,
  list,
  chevronRight,
  minus,
  plus,
  undo2,
  brain,
  check,
  ellipsis,
  file,
  fileText,
  chartLine,
  table,
  gauge,
  squareKanban,
  slidersHorizontal,
  messageCircleQuestion,
  square,
}

class LucideGlyphPainter extends CustomPainter {
  LucideGlyphPainter(this.glyph, this.color);
  final LucideGlyph glyph;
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
    final path = Path();
    switch (glyph) {
      case LucideGlyph.circleCheck:
        path.addOval(Rect.fromCircle(center: const Offset(12, 12), radius: 10));
        path.moveTo(9, 12);
        path.lineTo(11, 14);
        path.lineTo(15, 10);
      case LucideGlyph.circleX:
        path.addOval(Rect.fromCircle(center: const Offset(12, 12), radius: 10));
        path.moveTo(15, 9);
        path.lineTo(9, 15);
        path.moveTo(9, 9);
        path.lineTo(15, 15);
      case LucideGlyph.circleHelp:
        path.addOval(Rect.fromCircle(center: const Offset(12, 12), radius: 10));
        path.moveTo(9.09, 9);
        path.arcToPoint(const Offset(14.92, 10),
            radius: const Radius.circular(3), clockwise: true);
        path.cubicTo(14.92, 12, 11.92, 13, 11.92, 15);
        path.moveTo(12, 17);
        path.lineTo(12.01, 17);
      case LucideGlyph.loaderCircle:
        path.moveTo(21, 12);
        path.arcToPoint(const Offset(14.781, 3.44),
            radius: const Radius.circular(9),
            largeArc: true,
            clockwise: true);
      case LucideGlyph.arrowUpRight:
        path.moveTo(7, 7);
        path.lineTo(17, 7);
        path.lineTo(17, 17);
        path.moveTo(7, 17);
        path.lineTo(17, 7);
      case LucideGlyph.terminal:
        path.moveTo(4, 17);
        path.lineTo(10, 11);
        path.lineTo(4, 5);
        path.moveTo(12, 19);
        path.lineTo(20, 19);
      case LucideGlyph.repeat2:
        path.moveTo(2, 9);
        path.lineTo(5, 6);
        path.lineTo(8, 9);
        path.moveTo(13, 18);
        path.lineTo(7, 18);
        path.arcToPoint(const Offset(5, 16),
            radius: const Radius.circular(2), clockwise: true);
        path.lineTo(5, 6);
        path.moveTo(22, 15);
        path.lineTo(19, 18);
        path.lineTo(16, 15);
        path.moveTo(11, 6);
        path.lineTo(17, 6);
        path.arcToPoint(const Offset(19, 8),
            radius: const Radius.circular(2), clockwise: true);
        path.lineTo(19, 18);
      case LucideGlyph.pen:
        path.moveTo(21.174, 6.812);
        path.arcToPoint(const Offset(17.188, 2.825),
            radius: const Radius.circular(1), clockwise: false);
        path.lineTo(3.842, 16.174);
        path.arcToPoint(const Offset(3.342, 17.004),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(2.021, 21.356);
        path.arcToPoint(const Offset(2.644, 21.978),
            radius: const Radius.circular(0.5), clockwise: false);
        path.lineTo(6.997, 20.658);
        path.arcToPoint(const Offset(7.827, 20.161),
            radius: const Radius.circular(2), clockwise: false);
        path.close();
      case LucideGlyph.chevronDown:
        path.moveTo(6, 9);
        path.lineTo(12, 15);
        path.lineTo(18, 9);
      case LucideGlyph.workflow:
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 8, 8), const Radius.circular(2)));
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(13, 13, 8, 8), const Radius.circular(2)));
        path.moveTo(7, 11);
        path.lineTo(7, 15);
        path.arcToPoint(const Offset(9, 17),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(13, 17);
      case LucideGlyph.maximize2:
        path.moveTo(15, 3);
        path.lineTo(21, 3);
        path.lineTo(21, 9);
        path.moveTo(9, 21);
        path.lineTo(3, 21);
        path.lineTo(3, 15);
        path.moveTo(21, 3);
        path.lineTo(14, 10);
        path.moveTo(3, 21);
        path.lineTo(10, 14);
      case LucideGlyph.list:
        path.moveTo(3, 12);
        path.lineTo(3.01, 12);
        path.moveTo(3, 18);
        path.lineTo(3.01, 18);
        path.moveTo(3, 6);
        path.lineTo(3.01, 6);
        path.moveTo(8, 12);
        path.lineTo(21, 12);
        path.moveTo(8, 18);
        path.lineTo(21, 18);
        path.moveTo(8, 6);
        path.lineTo(21, 6);
      case LucideGlyph.chevronRight:
        path.moveTo(9, 18);
        path.lineTo(15, 12);
        path.lineTo(9, 6);
      case LucideGlyph.minus:
        path.moveTo(5, 12);
        path.lineTo(19, 12);
      case LucideGlyph.plus:
        path.moveTo(5, 12);
        path.lineTo(19, 12);
        path.moveTo(12, 5);
        path.lineTo(12, 19);
      case LucideGlyph.brain:
        // lucide v1.17.0 brain (verified against the published SVG).
        path.moveTo(12, 18);
        path.lineTo(12, 5);
        path.moveTo(15, 13);
        path.arcToPoint(const Offset(12, 9),
            radius: const Radius.circular(4.17), clockwise: true);
        path.arcToPoint(const Offset(9, 13),
            radius: const Radius.circular(4.17), clockwise: true);
        path.moveTo(17.598, 6.5);
        path.arcToPoint(const Offset(12, 5),
            radius: const Radius.circular(3), largeArc: true, clockwise: false);
        path.arcToPoint(const Offset(6.402, 6.5),
            radius: const Radius.circular(3), largeArc: true, clockwise: false);
        path.moveTo(17.997, 5.125);
        path.arcToPoint(const Offset(20.523, 10.895),
            radius: const Radius.circular(4), clockwise: true);
        path.moveTo(18, 18);
        path.arcToPoint(const Offset(20, 10.536),
            radius: const Radius.circular(4), clockwise: false);
        path.moveTo(19.967, 17.483);
        path.arcToPoint(const Offset(12, 18),
            radius: const Radius.circular(4), largeArc: true, clockwise: true);
        path.arcToPoint(const Offset(4.033, 17.483),
            radius: const Radius.circular(4), largeArc: true, clockwise: true);
        path.moveTo(6, 18);
        path.arcToPoint(const Offset(4, 10.536),
            radius: const Radius.circular(4), clockwise: true);
        path.moveTo(6.003, 5.125);
        path.arcToPoint(const Offset(3.477, 10.895),
            radius: const Radius.circular(4), clockwise: false);
      case LucideGlyph.check:
        path.moveTo(20, 6);
        path.lineTo(9, 17);
        path.lineTo(4, 12);
      case LucideGlyph.undo2:
        path.moveTo(9, 14);
        path.lineTo(4, 9);
        path.lineTo(9, 4);
        path.moveTo(4, 9);
        path.lineTo(14.5, 9);
        path.arcToPoint(const Offset(20, 14.5),
            radius: const Radius.circular(5.5), clockwise: true);
        path.arcToPoint(const Offset(14.5, 20),
            radius: const Radius.circular(5.5), clockwise: true);
        path.lineTo(11, 20);
      case LucideGlyph.ellipsis:
        // lucide v1.17.0 ellipsis (verified against the published SVG).
        path.addOval(Rect.fromCircle(center: const Offset(12, 12), radius: 1));
        path.addOval(Rect.fromCircle(center: const Offset(19, 12), radius: 1));
        path.addOval(Rect.fromCircle(center: const Offset(5, 12), radius: 1));
      case LucideGlyph.file:
      case LucideGlyph.fileText:
        // lucide v1.17.0 file / file-text (verified against the published SVGs).
        path.moveTo(6, 22);
        path.arcToPoint(const Offset(4, 20),
            radius: const Radius.circular(2), clockwise: true);
        path.lineTo(4, 4);
        path.arcToPoint(const Offset(6, 2),
            radius: const Radius.circular(2), clockwise: true);
        path.lineTo(14, 2);
        path.arcToPoint(const Offset(15.704, 2.706),
            radius: const Radius.circular(2.4), clockwise: true);
        path.lineTo(19.292, 6.294);
        path.arcToPoint(const Offset(20, 8),
            radius: const Radius.circular(2.4), clockwise: true);
        path.lineTo(20, 20);
        path.arcToPoint(const Offset(18, 22),
            radius: const Radius.circular(2), clockwise: true);
        path.close();
        path.moveTo(14, 2);
        path.lineTo(14, 7);
        path.arcToPoint(const Offset(15, 8),
            radius: const Radius.circular(1), clockwise: false);
        path.lineTo(20, 8);
        if (glyph == LucideGlyph.fileText) {
          path.moveTo(10, 9);
          path.lineTo(8, 9);
          path.moveTo(16, 13);
          path.lineTo(8, 13);
          path.moveTo(16, 17);
          path.lineTo(8, 17);
        }
      case LucideGlyph.chartLine:
        // lucide v1.17.0 chart-line.
        path.moveTo(3, 3);
        path.lineTo(3, 19);
        path.arcToPoint(const Offset(5, 21),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(21, 21);
        path.moveTo(19, 9);
        path.lineTo(14, 14);
        path.lineTo(10, 10);
        path.lineTo(7, 13);
      case LucideGlyph.table:
        // lucide v1.17.0 table.
        path.moveTo(12, 3);
        path.lineTo(12, 21);
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 18, 18), const Radius.circular(2)));
        path.moveTo(3, 9);
        path.lineTo(21, 9);
        path.moveTo(3, 15);
        path.lineTo(21, 15);
      case LucideGlyph.gauge:
        // lucide v1.17.0 gauge.
        path.moveTo(12, 14);
        path.lineTo(16, 10);
        path.moveTo(3.34, 19);
        path.arcToPoint(const Offset(20.66, 19),
            radius: const Radius.circular(10),
            largeArc: true,
            clockwise: true);
      case LucideGlyph.messageCircleQuestion:
        path.moveTo(2.992, 16.342);
        path.arcToPoint(const Offset(3.086, 17.509),
            radius: const Radius.circular(2), clockwise: true);
        path.relativeLineTo(-1.065, 3.29);
        path.arcToPoint(const Offset(3.257, 21.967),
            radius: const Radius.circular(1), clockwise: false);
        path.relativeLineTo(3.413, -0.998);
        path.arcToPoint(const Offset(7.769, 21.061),
            radius: const Radius.circular(2), clockwise: true);
        path.arcToPoint(const Offset(2.992, 16.342),
            radius: const Radius.circular(10),
            largeArc: true,
            clockwise: false);
        path.moveTo(9.09, 9);
        path.arcToPoint(const Offset(14.92, 10),
            radius: const Radius.circular(3), clockwise: true);
        path.cubicTo(14.92, 12, 11.92, 13, 11.92, 15);
        path.moveTo(12, 17);
        path.lineTo(12.01, 17);
      case LucideGlyph.square:
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 18, 18), const Radius.circular(2)));
      case LucideGlyph.slidersHorizontal:
        path.moveTo(10, 5);
        path.lineTo(3, 5);
        path.moveTo(12, 19);
        path.lineTo(3, 19);
        path.moveTo(14, 3);
        path.lineTo(14, 7);
        path.moveTo(16, 17);
        path.lineTo(16, 21);
        path.moveTo(21, 12);
        path.lineTo(12, 12);
        path.moveTo(21, 19);
        path.lineTo(16, 19);
        path.moveTo(21, 5);
        path.lineTo(14, 5);
        path.moveTo(8, 10);
        path.lineTo(8, 14);
        path.moveTo(8, 12);
        path.lineTo(3, 12);
      case LucideGlyph.squareKanban:
        // lucide v1.17.0 square-kanban.
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 18, 18), const Radius.circular(2)));
        path.moveTo(8, 7);
        path.lineTo(8, 14);
        path.moveTo(12, 7);
        path.lineTo(12, 11);
        path.moveTo(16, 7);
        path.lineTo(16, 16);
    }
    canvas.drawPath(path, p);
  }

  @override
  bool shouldRepaint(LucideGlyphPainter old) =>
      old.glyph != glyph || old.color != color;
}

/// A sized lucide glyph.
class LucideIcon extends StatelessWidget {
  const LucideIcon(this.glyph, {super.key, this.size = 14, this.color});

  final LucideGlyph glyph;
  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final c = color ?? IconTheme.of(context).color ?? const Color(0xFF000000);
    return CustomPaint(
      size: Size.square(size),
      painter: LucideGlyphPainter(glyph, c),
    );
  }
}

/// LoaderCircle with animate-spin (1s linear, off under reduced motion).
class SpinningLoader extends StatefulWidget {
  const SpinningLoader({super.key, this.size = 14, this.color});

  final double size;
  final Color? color;

  @override
  State<SpinningLoader> createState() => _SpinningLoaderState();
}

class _SpinningLoaderState extends State<SpinningLoader>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 1),
  )..repeat();

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final icon = LucideIcon(LucideGlyph.loaderCircle,
        size: widget.size, color: widget.color);
    if (MediaQuery.disableAnimationsOf(context)) return icon;
    return RotationTransition(turns: _c, child: icon);
  }
}
