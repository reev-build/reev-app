// Port of workflow-timeline/timeline-geometry.ts: horizontal timeline
// geometry constants and pure layout. Constants are verbatim from the design
// canvas (station width 168, gap 24, lamp at station left + 17).
import 'dart:math' as math;

import 'timeline_bands.dart' show arcLaneCount, PlacedArc;
import 'timeline_model.dart';

const double stationWidth = 168;
const double stationGap = 24;
const double stationPitch = stationWidth + stationGap;

/// Lamp centre from the station's left edge: margin 12 + radius 5.
const double markX = 17;

const double railRow = 24;

/// Height step between adjacent arc lanes.
const double arcLaneStep = 14;

/// Lowest arc lane above the rail centre line. Must hold the corner radius 8
/// plus the landing vertical so the arrowhead reads as dropping in.
const double arcBase = 26;

/// Spacing between adjacent arc terminals on one lamp.
const double terminalPitch = 10;
const double pillHeight = 32;
const double pillGap = 6;

/// Platform row (banded timelines only): station heads move here.
const double platformRow = 24;

/// Left edge of the caption; same as the lamp margin so lamp, name and pill
/// avatar share one vertical spine.
const double captionX = 12;

/// Fork point offset from the first station's left edge.
const double forkBack = 16;

/// Merge point offset from the joining station's left edge (negative = left).
const double mergeBack = 10;

/// Tail length with no predecessor / stub length with no join.
const double tailLength = 4;
const double stubLength = 6;

/// Fill head row: only on timelines with fills.
const double headRow = 24;

/// Extra width past the last station for a tail hole.
const double tailStubWidth = 40;

double timelineWidth(int count,
        {double inset = 0, bool tail = false}) =>
    count == 0
        ? 0
        : (count - 1) * stationPitch +
            stationWidth +
            inset +
            (tail ? tailStubWidth : 0);

double stationX(int index, [double inset = 0]) => index * stationPitch + inset;

double lampX(int index, [double inset = 0]) => stationX(index, inset) + markX;

double bandForkX(TimelineBand band, [double inset = 0]) =>
    band.from == 0 ? tailLength : stationX(band.from, inset) - forkBack;

double bandMergeX(TimelineBand band, [double inset = 0]) => band.join == null
    ? stationX(band.to, inset) + stationWidth + stubLength
    : stationX(band.join!, inset) - mergeBack;

TimelineBand? bandAt(List<TimelineBand> bands, int index) {
  for (final b in bands) {
    if (b.from <= index && index <= b.to) return b;
  }
  return null;
}

/// Where an arc's two ends hang. In-track arcs end on lamps; the rest treat a
/// band as one node (takeoff from its merge point, landing on its fork point).
class ArcEnds {
  const ArcEnds(
      {required this.inTrack, required this.fromBand, required this.toBand});
  final bool inTrack;
  final bool fromBand;
  final bool toBand;
}

ArcEnds arcEnds(
    TimelineArc arc, List<TimelineBand> bands, List<TimelineStation> stations) {
  final source = bandAt(bands, arc.from);
  final target = bandAt(bands, arc.to);
  int trackOf(int i) => i >= 0 && i < stations.length ? stations[i].track : 0;
  final inTrack = source != null &&
      identical(source, target) &&
      trackOf(arc.from) == arc.air &&
      trackOf(arc.to) == arc.air;
  return ArcEnds(
    fromBand: !inTrack && source != null,
    inTrack: inTrack,
    toBand: !inTrack && target != null,
  );
}

class _Terminal {
  _Terminal(this.arc, this.takeoff, this.side, this.lane);
  final int arc;
  final bool takeoff;

  /// Far end on the left -1, on the right 1.
  final int side;
  final int lane;
}

/// Slot offsets (px from lamp centre) for arc terminals: one slot per end on a
/// station, left-facing ends first, lowest lane outermost on each side.
/// Returns two columns aligned with [arcs]; non-lamp ends stay 0.
({List<double> takeoff, List<double> landing}) arcTerminalOffsets(
  List<TimelineArc> arcs,
  List<TimelineBand> bands,
  List<TimelineStation> stations,
) {
  final takeoff = List<double>.filled(arcs.length, 0);
  final landing = List<double>.filled(arcs.length, 0);
  final byStation = <int, List<_Terminal>>{};
  for (var j = 0; j < arcs.length; j++) {
    final arc = arcs[j];
    final ends = arcEnds(arc, bands, stations);
    if (!ends.fromBand) {
      byStation
          .putIfAbsent(arc.from, () => [])
          .add(_Terminal(j, true, arc.to > arc.from ? 1 : -1, arc.lane));
    }
    if (!ends.toBand) {
      byStation
          .putIfAbsent(arc.to, () => [])
          .add(_Terminal(j, false, arc.from > arc.to ? 1 : -1, arc.lane));
    }
  }
  for (final list in byStation.values) {
    // Stable sort (insertion order breaks ties), like Array.prototype.sort.
    final decorated = [for (var i = 0; i < list.length; i++) (i, list[i])];
    decorated.sort((a, b) {
      final l = a.$2, r = b.$2;
      final c = (l.side - r.side) != 0
          ? l.side - r.side
          : (l.side < 0 ? l.lane - r.lane : r.lane - l.lane);
      return c != 0 ? c : a.$1 - b.$1;
    });
    for (var k = 0; k < decorated.length; k++) {
      final t = decorated[k].$2;
      final offset = (k - (decorated.length - 1) / 2) * terminalPitch;
      if (t.takeoff) {
        takeoff[t.arc] = offset;
      } else {
        landing[t.arc] = offset;
      }
    }
  }
  return (landing: landing, takeoff: takeoff);
}

/// Rows of the timeline: every track's centre line, the platform row, the top
/// of the pill column, and the whole-rail right shift.
class TimelineLayout {
  const TimelineLayout({
    required this.rowY,
    required this.capY,
    required this.pillsTop,
    required this.inset,
    required this.banded,
  });

  /// Centre-line y per track; `rowY[0]` is the main line (lowest row).
  final List<double> rowY;

  /// Platform row centre; without bands it is the main row.
  final double capY;
  final double pillsTop;

  /// Rail shift: 12 when a band starts at station 0, else 0.
  final double inset;
  final bool banded;
}

/// Row layout, top to bottom `t = R-1 .. 0`: each track keeps its own air (arc
/// lanes), then a 24px rail row. With no bands R = 1 and the formula falls back
/// to the old "arc lanes + rail row", pixel for pixel.
TimelineLayout timelineLayout(
  List<TimelineArc> arcs,
  List<TimelineBand> bands, [
  bool heads = false,
]) {
  final banded = bands.isNotEmpty;
  final tracks =
      banded ? bands.fold<int>(2, (m, b) => math.max(m, b.tracks.length)) : 1;
  final rowY = List<double>.filled(tracks, 0);
  var y = heads ? headRow : 0.0;
  for (var t = tracks - 1; t >= 0; t--) {
    final lanes = arcLaneCount([
      for (final a in arcs)
        if (a.air == t) PlacedArc(a.from, a.to, a.lane),
    ]);
    final air = lanes == 0
        ? (t == tracks - 1 ? 6.0 : 0.0)
        : 8 + arcBase - railRow / 2 + arcLaneStep * (lanes - 1);
    y += air;
    rowY[t] = y + railRow / 2;
    y += railRow;
  }
  final capY = banded ? y + platformRow / 2 : rowY[0];
  if (banded) y += platformRow;
  return TimelineLayout(
    banded: banded,
    capY: capY,
    inset: banded && bands.any((b) => b.from == 0) ? captionX : 0,
    pillsTop: y + 8,
    rowY: rowY,
  );
}
