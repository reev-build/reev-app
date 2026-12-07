// Port of the pure part of WorkflowTimelineTracks.tsx: the track layer.
//
// Without bands the track segments stay a border in the station-head row
// (pixel for pixel). WITH bands the whole track moves into the arc layer:
// the main line runs the lowest row, branch tracks stack above it, a band
// forks before and merges after, two 8px quarter arcs lift a branch up and
// set it down again (branches go UP). Fork/merge curves and the main line's
// tail/stub grow out of bands that have no predecessor / join station, with
// the ink of the track's own entry / exit. Twin segments are not drawn on the
// card: the fork and merge already say "parallel".
import 'stream_chevrons.dart';
import 'svg_num.dart';
import 'timeline_geometry.dart';
import 'timeline_model.dart';

/// A point on the canvas.
typedef TimelinePoint = ({double x, double y});

enum RailPieceKind { fork, merge, tail, stub, stream }

/// One drawn piece of track: a path, an ink, and the two stations it joins
/// (test and debug handles).
class TimelineRailPiece {
  const TimelineRailPiece({
    required this.key,
    required this.d,
    required this.start,
    required this.end,
    required this.ink,
    this.kind,
    this.chevrons,
    this.from,
    this.to,
  });
  final String key;
  final String d;

  /// The path's first and last points, from the same numbers as [d]: the
  /// march light lays its gradient along them (MarchLight) instead of parsing
  /// the path back.
  final TimelinePoint start;
  final TimelinePoint end;
  final TimelineInk ink;

  /// fork/merge are the curves at a band's ends; tail/stub are the main
  /// line's bits without a predecessor / join station; stream is a stream
  /// rail: the path breaks in the middle by streamGap and [chevrons] is the
  /// gap's centre.
  final RailPieceKind? kind;
  final TimelinePoint? chevrons;
  final int? from;
  final int? to;
}

/// A path and its two ends: every piece kind in [timelineRailPieces] first
/// computes these three, then adds ink and stations.
typedef _RailShape = ({String d, TimelinePoint start, TimelinePoint end});

/// Track segments -> paths. An ordinary segment on one track is a straight
/// line on that row (lamp + 8 to lamp - 8); the main line's pieces run
/// through the fork and merge points, so the main line is naturally one
/// straight line. An ordinary segment whose ends sit in DIFFERENT bands can
/// only be the one between two neighbouring bands, drawn on the main line
/// from the first band's merge to the second band's fork.
List<TimelineRailPiece> timelineRailPieces(
  WorkflowTimelineModel model,
  TimelineLayout layout,
) {
  final bands = model.bands;
  final rails = model.rails;
  final stations = model.stations;
  final inset = layout.inset;
  final rowY = layout.rowY;
  final y0 = rowY[0];
  double rowOf(int track) => track < rowY.length ? rowY[track] : y0;
  double lx(int i) => lampX(i, inset);
  double forkX(TimelineBand band) => bandForkX(band, inset);
  double mergeX(TimelineBand band) => bandMergeX(band, inset);
  int trackOfStation(int i) => i < stations.length ? stations[i].track : 0;

  /// A straight segment on one row.
  _RailShape straight(double x1, double x2, double y) => (
        d: 'M${svgNum(x1)},${svgNum(y)} H${svgNum(x2)}',
        start: (x: x1, y: y),
        end: (x: x2, y: y)
      );

  /// Branch track t leaves the main line at forkX - 8(t-1), climbs to its row
  /// in two quarter arcs, then runs level to 8px before its first lamp.
  _RailShape forkPath(TimelineBand band, int track, int head) {
    final xf = forkX(band) - 8 * (track - 1);
    final yt = rowOf(track);
    return (
      d: 'M${svgNum(xf)},${svgNum(y0)} '
          'Q${svgNum(xf + 8)},${svgNum(y0)} ${svgNum(xf + 8)},${svgNum(y0 - 8)} '
          'V${svgNum(yt + 8)} '
          'Q${svgNum(xf + 8)},${svgNum(yt)} ${svgNum(xf + 16)},${svgNum(yt)} '
          'H${svgNum(lx(head) - 8)}',
      start: (x: xf, y: y0),
      end: (x: lx(head) - 8, y: yt),
    );
  }

  /// The merge is the fork's mirror: level from 8px past the last lamp to
  /// xm - 8, then down to the main line. The higher the track in the band,
  /// the further left its landing point.
  _RailShape mergePath(TimelineBand band, int track, int tail) {
    final xm = mergeX(band) - 8 * (band.tracks.length - 1 - track);
    final yt = rowOf(track);
    return (
      d: 'M${svgNum(lx(tail) + 8)},${svgNum(yt)} '
          'H${svgNum(xm - 8)} '
          'Q${svgNum(xm)},${svgNum(yt)} ${svgNum(xm)},${svgNum(yt + 8)} '
          'V${svgNum(y0 - 8)} '
          'Q${svgNum(xm)},${svgNum(y0)} ${svgNum(xm + 8)},${svgNum(y0)}',
      start: (x: lx(tail) + 8, y: yt),
      end: (x: xm + 8, y: y0),
    );
  }

  final pieces = <TimelineRailPiece>[];
  // A band without a predecessor / join station grows its own two ends: a
  // tail / stub of the main line plus the branch curves, with the ink of the
  // track's own entry / exit (the model has no rail for these; a fork or
  // merge segment needs that station to exist).
  for (final band in bands) {
    final main = band.tracks[0];
    if (band.pred == null) {
      final head = main.stations[0];
      final shape = straight(forkX(band) - tailLength, lx(head) - 8, y0);
      pieces.add(TimelineRailPiece(
        key: 'tail:${band.from}',
        d: shape.d,
        start: shape.start,
        end: shape.end,
        ink: main.entry,
        kind: RailPieceKind.tail,
        to: head,
      ));
      for (var t = 1; t < band.tracks.length; t++) {
        final track = band.tracks[t];
        final first = track.stations[0];
        final shape = forkPath(band, t, first);
        pieces.add(TimelineRailPiece(
          key: 'fork:${band.from}:$t',
          d: shape.d,
          start: shape.start,
          end: shape.end,
          ink: track.entry,
          kind: RailPieceKind.fork,
          to: first,
        ));
      }
    }
    if (band.join == null) {
      final last = main.stations[main.stations.length - 1];
      final shape = straight(lx(last) + 8, mergeX(band) + stubLength, y0);
      pieces.add(TimelineRailPiece(
        key: 'stub:${band.to}',
        d: shape.d,
        start: shape.start,
        end: shape.end,
        ink: main.exit,
        kind: RailPieceKind.stub,
        from: last,
      ));
      for (var t = 1; t < band.tracks.length; t++) {
        final track = band.tracks[t];
        final end = track.stations[track.stations.length - 1];
        final shape = mergePath(band, t, end);
        pieces.add(TimelineRailPiece(
          key: 'merge:${band.to}:$t',
          d: shape.d,
          start: shape.start,
          end: shape.end,
          ink: track.exit,
          kind: RailPieceKind.merge,
          from: end,
        ));
      }
    }
  }

  for (final rail in rails) {
    // Twin segments only say "these two run in parallel"; the card does not
    // draw them (the fork and merge already said so).
    if (rail.kind == TimelineRailKind.twin) continue;
    final from = rail.from, to = rail.to;
    if (rail.kind == TimelineRailKind.fork) {
      final band = bandAt(bands, to);
      if (band == null) continue;
      final shape = forkPath(band, trackOfStation(to), to);
      pieces.add(TimelineRailPiece(
          key: '$from>$to',
          d: shape.d,
          start: shape.start,
          end: shape.end,
          ink: rail.ink,
          kind: RailPieceKind.fork,
          from: from,
          to: to));
      continue;
    }
    if (rail.kind == TimelineRailKind.merge) {
      final band = bandAt(bands, from);
      if (band == null) continue;
      final shape = mergePath(band, trackOfStation(from), from);
      pieces.add(TimelineRailPiece(
          key: '$from>$to',
          d: shape.d,
          start: shape.start,
          end: shape.end,
          ink: rail.ink,
          kind: RailPieceKind.merge,
          from: from,
          to: to));
      continue;
    }
    final source = bandAt(bands, from);
    final target = bandAt(bands, to);
    if (source != null && target != null && source != target) {
      final shape = straight(mergeX(source), forkX(target), y0);
      pieces.add(TimelineRailPiece(
          key: '$from>$to',
          d: shape.d,
          start: shape.start,
          end: shape.end,
          ink: rail.ink,
          from: from,
          to: to));
      continue;
    }
    final yt = rowOf(trackOfStation(from));
    final x1 = lx(from) + 8;
    final x2 = lx(to) - 8;
    if (rail.kind == TimelineRailKind.stream) {
      // A stream rail: a straight line in two strokes, the middle gap left
      // open for the chevrons.
      final mid = (x1 + x2) / 2;
      pieces.add(TimelineRailPiece(
        key: '$from>$to',
        d: 'M${svgNum(x1)},${svgNum(yt)} H${svgNum(mid - streamGap / 2)} '
            'M${svgNum(mid + streamGap / 2)},${svgNum(yt)} H${svgNum(x2)}',
        start: (x: x1, y: yt),
        end: (x: x2, y: yt),
        ink: rail.ink,
        kind: RailPieceKind.stream,
        chevrons: (x: mid, y: yt),
        from: from,
        to: to,
      ));
      continue;
    }
    final shape = straight(x1, x2, yt);
    pieces.add(TimelineRailPiece(
        key: '$from>$to',
        d: shape.d,
        start: shape.start,
        end: shape.end,
        ink: rail.ink,
        from: from,
        to: to));
  }
  return pieces;
}
