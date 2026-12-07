// Port of workflow-timeline/timeline-ledge.ts: pure ledge geometry, one rail
// compressed at each end.
//
// The timeline scrolls freely; stations whose lamp scrolls past the viewport
// edge FOLD onto the ledge on that side: the same 10px lamp, 16px apart, with a
// short rail segment of the same ink between them. The rail row fades 40px
// beside the ledge; pills fade only at the viewport edge. Folding is a fixed
// point (a wider ledge hides more stations), so it iterates to stability.
//
// All coordinates are viewport coordinates (x = station lamp centre - scrollLeft).
// No widgets.
import 'dart:math' as math;

import 'timeline_geometry.dart';

const double ledgeLamp = 10;
const double ledgePitch = 16;
const double ledgePad = 8;
const double ledgeFade = 40;
const int ledgeMaxLamps = 3;

/// Width of the `+n` count.
const double _ledgeMore = 26;

/// A stub shorter than this is not drawn (it would be a dot).
const double _stubMin = 6;

/// Shortest scrollbar thumb.
const double _thumbMin = 24;

class TimelineFold {
  const TimelineFold({this.left = const [], this.right = const []});

  /// Stations folded to the left ledge (ascending).
  final List<int> left;

  /// Stations folded to the right ledge (ascending).
  final List<int> right;

  bool get isEmpty => left.isEmpty && right.isEmpty;
}

const TimelineFold noFold = TimelineFold();

/// Width of one ledge including both paddings (0 lamps = no ledge).
double ledgeWidth(int count) {
  if (count <= 0) return 0;
  final lamps =
      math.min(count, ledgeMaxLamps) * ledgePitch - (ledgePitch - ledgeLamp);
  return ledgePad + lamps + (count > ledgeMaxLamps ? _ledgeMore : 0) + ledgePad;
}

/// Fold set: stations whose lamp is under "ledge + fade", iterated to a fixed
/// point. An unmeasured viewport (width 0) folds nothing. [keep] is the station
/// the camera is flying to (never folded on either side: the stale scrollLeft
/// would flash a lamp on the ledge). [inset] is the whole-rail right shift.
TimelineFold foldStations(
  int count,
  double scrollLeft,
  double clientWidth, {
  int? keep,
  double inset = 0,
}) {
  if (count == 0 || clientWidth <= 0) return noFold;
  final xs = [for (var i = 0; i < count; i++) lampX(i, inset) - scrollLeft];
  var left = <int>[];
  var right = <int>[];
  for (var pass = 0; pass < 8; pass++) {
    final lw = left.isEmpty ? 0.0 : ledgeWidth(left.length) + ledgeFade;
    final rw = right.isEmpty ? 0.0 : ledgeWidth(right.length) + ledgeFade;
    final nextLeft = [
      for (var i = 0; i < xs.length; i++)
        if (xs[i] < lw && i != keep) i,
    ];
    final nextRight = [
      for (var i = 0; i < xs.length; i++)
        if (xs[i] > clientWidth - rw && i != keep && !nextLeft.contains(i)) i,
    ];
    if (nextLeft.length == left.length && nextRight.length == right.length)
      break;
    left = nextLeft;
    right = nextRight;
  }
  return left.isEmpty && right.isEmpty
      ? noFold
      : TimelineFold(left: left, right: right);
}

enum LedgeSide { left, right }

/// Lamps shown on a ledge (at most three, content end first) and the count.
({List<int> shown, int more}) ledgeLamps(List<int> indexes, LedgeSide side) {
  final more = math.max(0, indexes.length - ledgeMaxLamps);
  final shown = more == 0
      ? [...indexes]
      : side == LedgeSide.left
          ? indexes.sublist(more)
          : indexes.sublist(0, ledgeMaxLamps);
  return (shown: shown, more: more);
}

/// Width of the stub between a ledge and the first open station: left ledge,
/// from the ledge's inner edge to 6px before that lamp; right ledge, from the
/// last open station's slot end (not its lamp, which would cross the station
/// head text) to the ledge's inner edge. Under 6 is not drawn.
double ledgeStubWidth(
  TimelineFold fold,
  LedgeSide side,
  double scrollLeft,
  double clientWidth, {
  double inset = 0,
}) {
  final indexes = side == LedgeSide.left ? fold.left : fold.right;
  if (indexes.isEmpty) return 0;
  final inner = ledgeWidth(indexes.length) - ledgePad;
  final double width;
  if (side == LedgeSide.left) {
    final open = indexes.last + 1;
    width = lampX(open, inset) - scrollLeft - _stubMin - inner;
  } else {
    final open = indexes.first - 1;
    width = clientWidth -
        inner -
        (stationX(open, inset) + stationWidth - scrollLeft);
  }
  return width < _stubMin ? 0 : width.roundToDouble();
}

/// Whether content lies beyond each viewport edge (left: scrolled past; right:
/// not scrolled to the end).
class EdgeOverflow {
  const EdgeOverflow({required this.left, required this.right});
  final bool left;
  final bool right;
}

/// The scroll layer's mask as data (the reference emits two CSS gradient bands;
/// the painter turns this into the same two bands). Null when neither side
/// overflows.
///
/// Rail band (arc air + rail row, height [railBand]): a ledge side is fully
/// transparent under the ledge then fades in over 40px; an overflowing side
/// with no ledge fades 40px from the viewport edge. Pill band (the rest): only
/// the viewport-edge 40px fade, and only on a side with content beyond.
class TimelineMaskSpec {
  const TimelineMaskSpec({
    required this.railBand,
    required this.railLeftClear,
    required this.railRightClear,
    required this.railLeftFade,
    required this.railRightFade,
    required this.pillLeftFade,
    required this.pillRightFade,
  });

  /// Height of the rail band in px.
  final double railBand;

  /// Fully transparent width from the left (0 = none): ledge width + pad.
  final double railLeftClear;
  final double railRightClear;

  /// Whether a 40px fade follows the clear part (or starts at the edge).
  final bool railLeftFade;
  final bool railRightFade;
  final bool pillLeftFade;
  final bool pillRightFade;

  /// Opacity of a band at [x] of [width], from the spec's gradient stops.
  double railAlphaAt(double x, double width) {
    var a = 1.0;
    if (railLeftFade || railLeftClear > 0) {
      a = math.min(
          a,
          _ramp(x, railLeftClear,
              railLeftClear + (railLeftFade ? ledgeFade : 0)));
    }
    if (railRightFade || railRightClear > 0) {
      final from = width - railRightClear;
      a = math.min(
          a, 1 - _ramp(x, from - (railRightFade ? ledgeFade : 0), from));
    }
    return a;
  }

  double pillAlphaAt(double x, double width) {
    var a = 1.0;
    if (pillLeftFade) a = math.min(a, _ramp(x, 0, ledgeFade));
    if (pillRightFade) a = math.min(a, 1 - _ramp(x, width - ledgeFade, width));
    return a;
  }
}

double _ramp(double x, double from, double to) {
  if (to <= from) return x < from ? 0 : 1;
  return ((x - from) / (to - from)).clamp(0.0, 1.0);
}

TimelineMaskSpec? timelineMaskSpec(
    TimelineFold fold, double railBand, EdgeOverflow edges) {
  if (!edges.left && !edges.right) return null;
  return TimelineMaskSpec(
    railBand: railBand,
    railLeftClear:
        fold.left.isNotEmpty ? ledgeWidth(fold.left.length) + ledgePad : 0,
    railRightClear:
        fold.right.isNotEmpty ? ledgeWidth(fold.right.length) + ledgePad : 0,
    railLeftFade: fold.left.isNotEmpty || edges.left,
    railRightFade: fold.right.isNotEmpty || edges.right,
    pillLeftFade: edges.left,
    pillRightFade: edges.right,
  );
}

/// Scrollbar thumb: length = viewport^2 / content (at least 24), position by
/// scroll ratio. Null when nothing overflows.
({double left, double width})? scrollbarThumb(
  double scrollLeft,
  double clientWidth,
  double scrollWidth,
) {
  if (clientWidth <= 0 || scrollWidth <= clientWidth) return null;
  final width = math.max(_thumbMin, (clientWidth * clientWidth) / scrollWidth);
  final range = scrollWidth - clientWidth;
  final left = ((clientWidth - width) * scrollLeft.clamp(0.0, range)) / range;
  return (left: left.roundToDouble(), width: width.roundToDouble());
}

/// One camera flight: `scrollTo(target)` issued, not yet landed. [index] is not
/// folded while it flies. [from] is the last sampled scrollLeft: smooth scroll
/// only approaches the target monotonically, so "farther than last time" means
/// the user took over.
class CameraFlight {
  const CameraFlight(
      {required this.index, required this.target, required this.from});
  final int index;

  /// Landing point already clamped to `scrollWidth - clientWidth`.
  final double target;
  final double from;

  CameraFlight withFrom(double f) =>
      CameraFlight(index: index, target: target, from: f);
}

/// Is the flight still on after a scroll sample: landed (+-1px) or diverged
/// (user took over) ends it; otherwise remember this position. Decided by
/// scroll position only, never a timer.
CameraFlight? flightAfterScroll(CameraFlight? flight, double scrollLeft) {
  if (flight == null) return null;
  final distance = (scrollLeft - flight.target).abs();
  if (distance <= 1) return null;
  if (distance > (flight.from - flight.target).abs() + 1) return null;
  return scrollLeft == flight.from ? flight : flight.withFrom(scrollLeft);
}

/// Camera: scrollLeft that centres a station in the viewport (not below 0).
double stationCameraLeft(int index, double clientWidth, [double inset = 0]) =>
    math.max(0, stationX(index, inset) - (clientWidth - stationWidth) / 2);

/// Rail lookup key: a PAIR of stations, not the start (a station in a band can
/// grow several segments at once: main, fork, twin).
String railKey(int from, int to) => '$from>$to';
