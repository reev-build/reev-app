// Port of the pure part of WorkflowTimelineArcs.tsx: the arc layer, the
// timeline's only SVG layer, drawing the non-adjacent edges. From the source
// station's lamp the arc climbs to its lane, runs level to the target, and
// drops back onto the target's lamp, arrow pointing down. Each end of a
// station's arcs (landings and takeoffs alike) takes one slot, 10px apart
// (arcTerminalOffsets: far-end-on-the-left to the left, lowest lane outermost
// on each side), so an outgoing vertical never crosses an incoming arrow.
//
// With bands the band is ONE node: a source inside a band takes off from the
// band's merge point, a target inside a band lands on the band's fork point
// (landing 4px early; there is no lamp to stop at). An arc's height comes
// from its own AIR (arc.air): an arc within one track of a band lives in
// that track's air; cross-track and band-level arcs live in the topmost air.
// Verticals run to the ENDPOINT'S OWN row: a station takes off from its
// lamp's row, a band from its merge / fork point on the main line.
import 'stream_chevrons.dart';
import 'svg_num.dart';
import 'timeline_geometry.dart';
import 'timeline_model.dart';

/// The march light's path is cut 6px short: it stops at the arrow's root.
const double marchLightCut = 6;

/// Arrowhead marker (SVG marker M0,0.5 L7,4 L0,7.5 Z in a 0 0 8 8 box, 6x6,
/// refX 7 refY 4, auto-start-reverse). The painter draws this triangle at the
/// path end, pointing down.
const String arcArrowPath = 'M0,0.5 L7,4 L0,7.5 Z';

/// One non-adjacent edge as drawn.
class TimelineArcPiece {
  const TimelineArcPiece({
    required this.key,
    required this.from,
    required this.to,
    required this.stream,
    required this.ink,
    required this.strokeInk,
    required this.d,
    this.chevrons,
    this.chevronDirection,
    this.marchD,
    this.marchFrom,
    this.marchTo,
  });
  final String key;
  final int from;
  final int to;
  final bool stream;

  /// The arc's own ink (drives the chevrons).
  final TimelineInk ink;

  /// Stroke and marker ink: march arcs draw as strong (the march shows
  /// through the light, not the stroke).
  final TimelineInk strokeInk;
  final String d;

  /// Stream arc: the level run breaks in the middle for a chevron group at
  /// this point, pointing along the arc.
  final ({double x, double y})? chevrons;
  final StreamDirection? chevronDirection;

  /// Marching edge: a still light over the same path, cut 6px short at the
  /// arrow's root, brightest at the lamp end.
  final String? marchD;
  final ({double x, double y})? marchFrom;
  final ({double x, double y})? marchTo;
}

/// The arcs of one timeline as drawable pieces. [stations] is the FULL list
/// (not a draft-truncated slice): arc indexes point into it and read every
/// station's track.
List<TimelineArcPiece> timelineArcPieces(
  List<TimelineArc> arcs,
  List<TimelineBand> bands,
  List<TimelineStation> stations,
  TimelineLayout layout,
) {
  final terminals = arcTerminalOffsets(arcs, bands, stations);
  final inset = layout.inset;
  final rowY = layout.rowY;
  double rowOf(int track) => track < rowY.length ? rowY[track] : rowY[0];
  int trackOf(int index) => index < stations.length ? stations[index].track : 0;

  return [
    for (var j = 0; j < arcs.length; j++)
      _arcPiece(
          arcs[j], j, bands, stations, rowOf, trackOf, terminals, inset, rowY),
  ];
}

TimelineArcPiece _arcPiece(
  TimelineArc arc,
  int j,
  List<TimelineBand> bands,
  List<TimelineStation> stations,
  double Function(int) rowOf,
  int Function(int) trackOf,
  ({List<double> takeoff, List<double> landing}) terminals,
  double inset,
  List<double> rowY,
) {
  final ends = arcEnds(arc, bands, stations);
  final source = bandAt(bands, arc.from);
  final target = bandAt(bands, arc.to);
  final ly = rowOf(arc.air) - arcBase - arcLaneStep * arc.lane;
  // Lamp ends each take their own slot; fork and merge points are one point,
  // not a row of lamps, and take no slot (their offset is always 0).
  final xa = ends.fromBand && source != null
      ? bandMergeX(source, inset)
      : lampX(arc.from, inset) + terminals.takeoff[j];
  final xb = ends.toBand && target != null
      ? bandForkX(target, inset)
      : lampX(arc.to, inset) + terminals.landing[j];
  final sign = xb < xa ? -1 : 1;
  // Takeoff and landing hug the ENDPOINT'S OWN row: a band is its merge /
  // fork point on the main line, a station its lamp's row.
  final ya = ends.fromBand ? rowY[0] - 3 : rowOf(trackOf(arc.from)) - 7;
  final yb = ends.toBand ? rowY[0] - 4 : rowOf(trackOf(arc.to)) - 9;
  final mid = (xa + xb) / 2;
  final across = arc.stream
      ? 'H${svgNum(mid - (streamGap / 2) * sign)} '
          'M${svgNum(mid + (streamGap / 2) * sign)},${svgNum(ly)} '
          'H${svgNum(xb - 8 * sign)}'
      : 'H${svgNum(xb - 8 * sign)}';
  final d = 'M${svgNum(xa)},${svgNum(ya)} '
      'V${svgNum(ly + 8)} '
      'Q${svgNum(xa)},${svgNum(ly)} ${svgNum(xa + 8 * sign)},${svgNum(ly)} '
      '$across '
      'Q${svgNum(xb)},${svgNum(ly)} ${svgNum(xb)},${svgNum(ly + 8)} '
      'V${svgNum(yb)}';
  final march = arc.ink == TimelineInk.march && !arc.stream;
  return TimelineArcPiece(
    key: '${arc.from}-${arc.to}-${arc.air}',
    from: arc.from,
    to: arc.to,
    stream: arc.stream,
    ink: arc.ink,
    strokeInk: arc.ink == TimelineInk.march ? TimelineInk.strong : arc.ink,
    d: d,
    chevrons: arc.stream ? (x: mid, y: ly) : null,
    chevronDirection: arc.stream
        ? (sign < 0 ? StreamDirection.left : StreamDirection.right)
        : null,
    marchD: march
        ? 'M${svgNum(xa)},${svgNum(ya)} '
            'V${svgNum(ly + 8)} '
            'Q${svgNum(xa)},${svgNum(ly)} ${svgNum(xa + 8 * sign)},${svgNum(ly)} '
            '$across '
            'Q${svgNum(xb)},${svgNum(ly)} ${svgNum(xb)},${svgNum(ly + 8)} '
            'V${svgNum(yb - marchLightCut)}'
        : null,
    marchFrom: march ? (x: xa, y: ya) : null,
    marchTo: march ? (x: xb, y: yb - marchLightCut) : null,
  );
}
