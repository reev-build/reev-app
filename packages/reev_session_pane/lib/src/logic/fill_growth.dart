// Port of the pure part of use-fill-growth.ts: the GROWTH of a fill. When a
// fill joins the run, the stations right of the insertion column slide open
// by the inserted width: a 320ms transform that starts at -width and lands on
// the layout position (the new position IS the layout position; the animation
// only starts from -width). The new stations themselves land with wf-land /
// wf-rail-grow and the region stays fresh two seconds, all elsewhere.
//
// The model has no time and no history, so "how many stations were inserted"
// comes from comparing two frames: a newly appeared fill head plus a station
// count delta. The first frame has no previous frame: cold-opening an already
// filled timeline does not slide. The camera does not move: the fill's first
// station shares the hole's index and x, so an unchanged scrollLeft keeps the
// camera on the waiting station's x.
import 'timeline_geometry.dart';
import 'timeline_model.dart';

const int slideMs = 320;

class FillSlide {
  const FillSlide(
      {required this.after, required this.shift, required this.key});

  /// Stations with an index greater than this slide.
  final int after;

  /// The inserted width (px): stations slide from -shift to 0.
  final double shift;

  /// Bumped per growth so two growths in a row each play once.
  final int key;
}

/// The remembered shape of the previous frame.
typedef FillSeenShape = ({int stations, List<String> fills});

/// What grew from the previous frame to this one: a NEW fill head and a
/// station count increase, otherwise nothing.
({int after, double shift})? fillGrowth(
    FillSeenShape previous, WorkflowTimelineModel model) {
  final grown = model.fills
      .where((fill) => !previous.fills.contains(fill.holeId))
      .toList();
  final delta = model.stations.length - previous.stations;
  if (grown.isEmpty || delta <= 0) return null;
  final after = grown.map((fill) => fill.to).reduce((a, b) => a > b ? a : b);
  return (after: after, shift: delta * stationPitch);
}
