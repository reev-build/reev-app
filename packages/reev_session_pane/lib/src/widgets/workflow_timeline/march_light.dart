import 'package:material_ui/material_ui.dart';

import '../../logic/march_light.dart';
import '../../logic/stage_lamps.dart';
import '../../logic/stream_chevrons.dart';
import 'ink_colors.dart';
import 'svg_path.dart';

/// The march light (WorkflowMarchLight): a round-cap stroke over the same
/// path, painted with a linear gradient from the path's start to its end,
/// warning colour, transparent until [marchLightFullStop]. The painter sits
/// in the same coordinate space as the path it lights.
class MarchLightPainter extends CustomPainter {
  MarchLightPainter(this.d, this.spec, this.warning) : _path = parseSvgPath(d);

  final String d;
  final MarchLightSpec spec;
  final Color warning;
  final Path _path;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Rect.fromPoints(
      Offset(spec.from.x, spec.from.y),
      Offset(spec.to.x, spec.to.y),
    );
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = marchLightWidth
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..shader = LinearGradient(
        colors: [warning.withValues(alpha: 0), warning],
        stops: const [0, marchLightFullStop],
        begin: spec.alongY ? Alignment.topCenter : Alignment.centerLeft,
        end: spec.alongY ? Alignment.bottomCenter : Alignment.centerRight,
      ).createShader(rect);
    canvas.drawPath(_path, paint);
  }

  @override
  bool shouldRepaint(MarchLightPainter old) =>
      old.d != d || old.spec != spec || old.warning != warning;
}

/// One group of stream chevrons centred on (x, y)
/// (WorkflowStreamChevrons). March ink animates the glyphs one after another
/// (wf-stream-flow: [streamCycleS]s cycle, [streamStaggerS]s apart).
/// INFERRED: the exact wf-stream-flow keyframes are not in the export; each
/// glyph's opacity peaks in turn (0.45 → 1 → 0.45) over the cycle.
class StreamChevrons extends StatelessWidget {
  const StreamChevrons({
    super.key,
    required this.x,
    required this.y,
    required this.direction,
    required this.ink,
  });

  final double x;
  final double y;
  final StreamDirection direction;
  final TimelineInk ink;

  @override
  Widget build(BuildContext context) {
    final box = streamChevronBox(direction);
    // The widget's box is centred on (x, y) by its host; the glyphs are
    // built around the box's own centre (the DOM original's local coords).
    final paths = streamChevronPaths(box.width / 2, box.height / 2, direction);
    final color = chevronStrokeColor(context, ink);
    final animate = ink == TimelineInk.march &&
        !MediaQuery.disableAnimationsOf(context);
    return SizedBox(
      width: box.width,
      height: box.height,
      child: animate
          ? _ChevronMarch(paths: paths, color: color)
          : CustomPaint(painter: _ChevronPainter(paths, color, null)),
    );
  }
}

class _ChevronMarch extends StatefulWidget {
  const _ChevronMarch({required this.paths, required this.color});
  final List<String> paths;
  final Color color;

  @override
  State<_ChevronMarch> createState() => _ChevronMarchState();
}

class _ChevronMarchState extends State<_ChevronMarch>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: Duration(milliseconds: (streamCycleS * 1000).round()),
  )..repeat();

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
        animation: _c,
        builder: (context, _) => CustomPaint(
          painter: _ChevronPainter(widget.paths, widget.color, _c.value),
        ),
      );
}

class _ChevronPainter extends CustomPainter {
  _ChevronPainter(List<String> paths, this.color, this.marchT)
      : _paths = [for (final p in paths) parseSvgPath(p)];

  final List<Path> _paths;
  final Color color;

  /// Position in the 1.2s march cycle, 0..1; null = still.
  final double? marchT;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.35
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    for (var k = 0; k < _paths.length; k++) {
      var alpha = 1.0;
      if (marchT != null) {
        // INFERRED wf-stream-flow: glyph k peaks at k * 0.15s into the cycle.
        final t =
            (marchT! - k * (streamStaggerS / streamCycleS) + 1) % 1;
        final wave = t < 0.5 ? t * 2 : (1 - t) * 2;
        alpha = 0.45 + 0.55 * wave;
      }
      paint.color = color.withValues(alpha: alpha);
      canvas.drawPath(_paths[k], paint);
    }
  }

  @override
  bool shouldRepaint(_ChevronPainter old) =>
      old.color != color || old.marchT != marchT;
}
