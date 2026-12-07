// Port of WorkflowMarchLight.tsx: the light of a marching edge. The edge the
// control flow took INTO the running station gets a second 1.5px round-capped
// stroke of the same path, painted with a user-space gradient: fully
// transparent at the path's start, full warning colour at 80% — brightest at
// the lamp end, fading towards where the control flow came from, as if the
// lamp lit its own way here. It does NOT move: the marching edge speaks of
// the past (the control flow took this edge); motion belongs to the running
// lamp's own pulse. (It used to be warning dashes rolling along the path,
// which read as "still hurrying from the last station".)

/// Gradient stop of the full warning colour (transparent at 0).
const double marchLightFullStop = 0.8;

/// Stroke width of the light.
const double marchLightWidth = 1.5;

/// The gradient's axis: along x between the path's two ends (the timeline's
/// arcs, forks and merges are horizontal except two short verticals, so this
/// is enough); a path whose ends share an x (none on the spine, but guard)
/// runs along y instead.
class MarchLightSpec {
  const MarchLightSpec(
      {required this.alongY, required this.from, required this.to});

  /// True: the gradient runs along y (from.y -> to.y); false: along x.
  final bool alongY;
  final ({double x, double y}) from;
  final ({double x, double y}) to;
}

MarchLightSpec marchLightSpec(
        ({double x, double y}) from, ({double x, double y}) to) =>
    MarchLightSpec(alongY: from.x == to.x, from: from, to: to);
