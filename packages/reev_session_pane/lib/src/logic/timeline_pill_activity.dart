// Port of workflow-timeline/timeline-pill-activity.ts: what a pill is doing.
import 'timeline_model.dart';
import 'workflow_graph.dart';

/// Running step's label first, else the last settled one, else the first.
/// Hole sites (kind `hole`) are not asks and give no label.
({String label, int asks, int reads}) pillActivity(
  WorkflowGraph graph,
  WorkflowRun? run,
  TimelinePill pill,
) {
  final stepsById = {for (final s in graph.steps) s.id: s};
  final statuses = run == null
      ? const <String, StepRunStatus>{}
      : workflowRunOverlay(run, graph).statuses;
  var asks = 0, reads = 0;
  String? running, done, first;
  for (final id in pill.stepIds) {
    final step = stepsById[id];
    if (step == null || step.kind == 'hole') continue;
    if (step.kind == 'world-read') {
      reads += 1;
    } else {
      asks += 1;
    }
    first ??= step.label;
    final status = statuses[id];
    if (status == StepRunStatus.running) {
      running ??= step.label;
    } else if (status == StepRunStatus.done || status == StepRunStatus.failed) {
      done = step.label;
    }
  }
  return (asks: asks, label: running ?? done ?? first ?? '', reads: reads);
}
