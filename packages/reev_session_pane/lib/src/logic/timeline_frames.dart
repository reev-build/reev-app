// Port of workflow-timeline/timeline-frames.ts: the 1px frame around a fill
// (presentation.md "Holes on the timeline", "The stroke"). Drawn only while the
// pointer is on the head (or focus is on it), and for two seconds after a fill
// lands. One stroke: from the top-edge start, clockwise, back to start. Pure
// geometry, no widgets.
import 'dart:math' as math;

import 'timeline_geometry.dart';
import 'timeline_holes.dart';
import 'timeline_model.dart';

const double frameOutset = 8;
const double frameNestInset = 4;
const double frameRadius = 8;
const double frameLegendGap = 4;

/// Integer-pixel bounding box; [start] is the pen x on the top edge, absent
/// means start at the top-left corner.
class FrameBox {
  const FrameBox({
    required this.x0,
    required this.y0,
    required this.x1,
    required this.y1,
    this.start,
  });
  final double x0;
  final double y0;
  final double x1;
  final double y1;
  final double? start;

  FrameBox clamped(double width, double height) => FrameBox(
        x0: math.max(0, x0),
        x1: math.min(width, x1),
        y0: math.max(0, y0),
        y1: math.min(height, y1),
        start: start,
      );

  @override
  bool operator ==(Object other) =>
      other is FrameBox &&
      other.x0 == x0 &&
      other.y0 == y0 &&
      other.x1 == x1 &&
      other.y1 == y1 &&
      other.start == start;

  @override
  int get hashCode => Object.hash(x0, y0, x1, y1, start);

  @override
  String toString() => 'FrameBox($x0,$y0,$x1,$y1,start:$start)';
}

class TimelineFrame {
  const TimelineFrame({required this.holeId, required this.box, this.filledAt});
  final String holeId;
  final FrameBox box;

  /// Fill time: the fresh (two second) state is computed from it.
  final int? filledAt;
}

String _num(double v) {
  // JS number-to-string parity for the values we produce (whole or .5).
  if (v == v.roundToDouble()) return v.toInt().toString();
  return v.toString();
}

/// One-stroke path starting at the top edge's `start`, clockwise. A 1px line
/// sits on half pixels to stay crisp: the box insets by half a pixel.
String framePath(FrameBox box, [double radius = frameRadius]) {
  final x0 = box.x0 + 0.5;
  final y0 = box.y0 + 0.5;
  final x1 = box.x1 - 0.5;
  final y1 = box.y1 - 0.5;
  final r =
      math.max(0.0, math.min(radius, math.min((x1 - x0) / 2, (y1 - y0) / 2)));
  final start = math.min(math.max(box.start ?? x0 + r, x0 + r), x1 - r);
  String p(double a, double b) => '${_num(a)},${_num(b)}';
  return [
    'M${p(start, y0)}',
    'H${_num(x1 - r)}',
    'Q${p(x1, y0)} ${p(x1, y0 + r)}',
    'V${_num(y1 - r)}',
    'Q${p(x1, y1)} ${p(x1 - r, y1)}',
    'H${_num(x0 + r)}',
    'Q${p(x0, y1)} ${p(x0, y1 - r)}',
    'V${_num(y0 + r)}',
    'Q${p(x0, y0)} ${p(x0 + r, y0)}',
    'H${_num(start)}',
  ].join(' ');
}

/// Fill without phases: the hole's own station carries the pen mark and is not
/// in `fills` (its frame wraps just its column).
class FillMark {
  const FillMark({required this.holeId, required this.index, this.filledAt});
  final String holeId;
  final int index;
  final int? filledAt;
}

List<FillMark> fillMarksOf(
    List<TimelineStation> stations, List<TimelineFill> fills) {
  final headed = {for (final f in fills) f.holeId};
  return [
    for (var index = 0; index < stations.length; index++)
      if (stations[index].hole case final hole?
          when hole.state == TimelineHoleState.filled &&
              !headed.contains(hole.siteId))
        FillMark(holeId: hole.siteId, index: index, filledAt: hole.filledAt),
  ];
}

/// Layers of fills that start at the same column and enclose [fill].
int _sameStartDepth(
        TimelineFill fill, List<TimelineFill> fills, HoleParents parents) =>
    fills
        .where((o) =>
            o.holeId != fill.holeId &&
            o.from == fill.from &&
            fillContains(o.holeId, fill.holeId, parents))
        .length;

/// Layers of fills that enclose [holeId] (the side panel insets by this).
int fillDepthOf(String holeId, List<TimelineFill> fills, HoleParents parents) =>
    fills
        .where((o) =>
            o.holeId != holeId && fillContains(o.holeId, holeId, parents))
        .length;

/// Frames on the card. Headed fill: x from first column left - 8 to last
/// column right + 8; y from the head row centre to 8px below its tallest pill
/// column (no pills: 4px below the rail/platform row). Same-start nested
/// frames inset 4px per layer left, right and bottom. Headless fill: its own
/// column, 4px above the rail row to 8px below its pills, from the top-left.
/// Always clamped to the timeline canvas.
List<TimelineFrame> timelineFrames({
  required List<TimelineFill> fills,
  required List<TimelineStation> stations,
  required TimelineLayout layout,
  required double Function(int index) columnHeight,
  required double height,
  required double width,
  required double inset,
  required HoleParents parents,
}) {
  double bottomOf(int from, int to) {
    var tallest = 0.0;
    for (var i = from; i <= to; i++) {
      tallest = math.max(tallest, columnHeight(i));
    }
    return tallest > 0
        ? layout.pillsTop + tallest + frameOutset
        : layout.pillsTop - 4;
  }

  final frames = <TimelineFrame>[
    for (final fill in fills)
      () {
        final k = _sameStartDepth(fill, fills, parents) * frameNestInset;
        return TimelineFrame(
          holeId: fill.holeId,
          box: FrameBox(
            x0: stationX(fill.from, inset) - frameOutset + k,
            x1: stationX(fill.to, inset) + stationWidth + frameOutset - k,
            y0: headRow / 2,
            y1: bottomOf(fill.from, fill.to) - k,
            start: stationX(fill.from, inset) + markX,
          ).clamped(width, height),
          filledAt: fill.filledAt,
        );
      }(),
  ];
  for (final mark in fillMarksOf(stations, fills)) {
    final track = mark.index < stations.length ? stations[mark.index].track : 0;
    final rowY =
        track < layout.rowY.length ? layout.rowY[track] : layout.rowY[0];
    frames.add(TimelineFrame(
      holeId: mark.holeId,
      box: FrameBox(
        x0: stationX(mark.index, inset) - frameOutset,
        x1: stationX(mark.index, inset) + stationWidth + frameOutset,
        y0: rowY - railRow / 2 - 4,
        y1: bottomOf(mark.index, mark.index),
      ).clamped(width, height),
      filledAt: mark.filledAt,
    ));
  }
  return frames;
}

/// Gaps the head row cuts in the top edge (legend): one rectangle per row,
/// 4px of air each side. Unmeasured (width 0) rows cut nothing.
List<({double x, double width})> legendGaps(
        List<({double left, double width})> rows) =>
    [
      for (final row in rows)
        if (row.width > 0)
          (x: row.left - frameLegendGap, width: row.width + 2 * frameLegendGap),
    ];

/// Side panel frame constants.
const double spineFrameLeft = 8;
const double spineFrameRight = 12;
const double spineRailX = 21;

/// Side panel frame: x from 8 to list right - 12, inset 4 per nesting layer.
/// Titled fill: from the title centre to 4px below its last section, pen at the
/// rail x (21). Headless: wraps its own section, 2px in top and bottom, from
/// the top-left. Vertical position is measured by the caller.
FrameBox spineFrameBox({
  required double top,
  required double bottom,
  required double width,
  required int depth,
  required bool headed,
}) {
  final k = depth * frameNestInset;
  return headed
      ? FrameBox(
          x0: spineFrameLeft + k,
          x1: width - spineFrameRight - k,
          y0: (top + headRow / 2).roundToDouble(),
          y1: (bottom + 4).roundToDouble(),
          start: spineRailX,
        )
      : FrameBox(
          x0: spineFrameLeft + k,
          x1: width - spineFrameRight - k,
          y0: (top + 2).roundToDouble(),
          y1: (bottom - 2).roundToDouble(),
        );
}
