// Port of workflow-timeline/timeline-cache.ts: one model per (graph, run)
// object identity. Expando keys are weak, so frames that emit a new run object
// let the previous entry be collected.
import 'workflow_graph.dart';

final Expando<Expando<Object>> _byRun =
    Expando<Expando<Object>>('timelineByRun');

/// Sentinel standing in for "no run" (static graphs: confirm dialog, fill row).
final Object _noRun = Object();

Model sharedTimelineModel<Model extends Object>(
  WorkflowGraph graph,
  WorkflowRun? run,
  Model Function() build,
) {
  final runKey = run ?? _noRun;
  var byGraph = _byRun[runKey];
  if (byGraph == null) {
    byGraph = Expando<Object>('timelineByGraph');
    _byRun[runKey] = byGraph;
  }
  final hit = byGraph[graph];
  if (hit != null) return hit as Model;
  final model = build();
  byGraph[graph] = model;
  return model;
}
