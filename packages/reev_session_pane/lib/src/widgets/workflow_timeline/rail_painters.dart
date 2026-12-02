import 'package:material_ui/material_ui.dart';

import '../../logic/march_light.dart';
import '../../logic/stage_lamps.dart';
import '../../logic/timeline_arcs.dart';
import '../../logic/timeline_tracks.dart';
import 'march_light.dart';
import 'svg_path.dart';

/// The continuous rail segments below the stations
/// (WorkflowTimelineTracks): each piece is a 2px round-cap stroke, ink from
/// `railStrokeColor`; march pieces also carry a [MarchLightPainter] over the
/// same path (the light moves, the stroke stays strong).
class TracksPainter extends CustomPainter {
  TracksPainter(this.pieces, this.faint, this.strong, this.warning);

  final List<TimelineRailPiece> pieces;
  final Color faint;
  final Color strong;
  final Color warning;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    for (final piece in pieces) {
      paint.color = switch (piece.ink) {
        TimelineInk.faint => faint,
        TimelineInk.strong || TimelineInk.march => strong,
      };
      canvas.drawPath(parseSvgPath(piece.d), paint);
      if (piece.ink == TimelineInk.march) {
        MarchLightPainter(
          piece.d,
          marchLightSpec(
            (x: piece.start.x, y: piece.start.y),
            (x: piece.end.x, y: piece.end.y),
          ),
          warning,
        ).paint(canvas, size);
      }
    }
  }

  @override
  bool shouldRepaint(TracksPainter old) =>
      old.faint != faint || old.strong != strong || old.warning != warning;
}

/// The phase and stream arcs (WorkflowTimelineArcs): each arc is a 1px
/// stroke in its stroke ink (march draws as strong), a FILLED arrowhead at
/// its end (the marker path, pointing down: every arc's tail is a vertical
/// drop onto its target), chevrons in the mid-gap of a stream arc, and a
/// [MarchLightPainter] on a marching non-stream arc.
class ArcsPainter extends CustomPainter {
  ArcsPainter(this.pieces, this.faint, this.strong, this.warning);

  final List<TimelineArcPiece> pieces;
  final Color faint;
  final Color strong;
  final Color warning;

  @override
  void paint(Canvas canvas, Size size) {
    final stroke = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final fill = Paint()..style = PaintingStyle.fill;
    for (final piece in pieces) {
      final color = switch (piece.strokeInk) {
        TimelineInk.faint => faint,
        TimelineInk.strong || TimelineInk.march => strong,
      };
      stroke.color = color;
      final path = parseSvgPath(piece.d);
      canvas.drawPath(path, stroke);
      // Marker: refX 7 refY 4, auto-start-reverse, FILLED. Every tail is a
      // vertical drop, so the rotated marker is a triangle: tip at the
      // path's end, 7px tall, 7px wide (the marker path, turned +90deg).
      final end = _pathEnd(path);
      if (end != null) {
        fill.color = color;
        canvas.drawPath(
          Path()
            ..moveTo(end.dx, end.dy)
            ..lineTo(end.dx + 3.5, end.dy - 7)
            ..lineTo(end.dx - 3.5, end.dy - 7)
            ..close(),
          fill,
        );
      }
      if (piece.marchD != null) {
        MarchLightPainter(
          piece.marchD!,
          marchLightSpec(piece.marchFrom!, piece.marchTo!),
          warning,
        ).paint(canvas, size);
      }
    }
  }

  static Offset? _pathEnd(Path path) {
    Offset? end;
    for (final metric in path.computeMetrics()) {
      end = metric.getTangentForOffset(metric.length)?.position ?? end;
    }
    return end;
  }

  @override
  bool shouldRepaint(ArcsPainter old) =>
      old.faint != faint || old.strong != strong || old.warning != warning;
}
