// Port of workflow-timeline/stage-lamps.ts. Pure: no widgets, no time.
import 'timeline_bands.dart';
import 'workflow_graph.dart';

/// `currentPhase` relation to a station: same name rule as `phaseEntryFor`.
bool isCurrentPhase(WorkflowRun? run, String? name) =>
    phaseNameMatches(name, run?.currentPhase);

/// Station lamp from the sequential rules. Member nodes speak first (running
/// and failed are hard facts), then control flow, then the entry record.
StepRunStatus? stationStatus(
  WorkflowRun? run,
  StepRunStatus? nodeStatus,
  bool current,
  bool entered,
) {
  if (run == null) return null;
  if (nodeStatus == StepRunStatus.running ||
      nodeStatus == StepRunStatus.failed) {
    return nodeStatus;
  }
  final live =
      run.status == RunStatus.running || run.status == RunStatus.pending;
  if (current && live) return StepRunStatus.running;
  if (current) {
    return run.status == RunStatus.completed
        ? StepRunStatus.done
        : StepRunStatus.failed;
  }
  if (nodeStatus != null) return nodeStatus;
  return entered ? StepRunStatus.done : StepRunStatus.pending;
}

/// Stage lamps and stream ink (presentation.md "Station status", "Ink").
/// A stage is a station with alongside partners or a stream and at least one
/// member step; its lamp reads only its own nodes and the stations feeding it.
List<StepRunStatus?> stageStatuses({
  required WorkflowRun? run,
  required List<StepRunStatus?> nodeStatuses,
  required List<bool> entered,
  required List<bool> hasMembers,
  required List<List<int>> alongside,
  required List<StreamSpec> streams,
  required List<StepRunStatus?> sequential,
}) {
  if (run == null) return [...sequential];
  final parallel = <int>{
    for (final s in streams) ...[s.from, s.to],
    for (var i = 0; i < alongside.length; i++)
      if (alongside[i].isNotEmpty) ...[i, ...alongside[i]],
  };
  final n = nodeStatuses.length;
  final stage = [
    for (var i = 0; i < n; i++)
      (i < hasMembers.length && hasMembers[i]) && parallel.contains(i),
  ];
  final live =
      run.status == RunStatus.running || run.status == RunStatus.pending;
  final feeders = List.generate(n, (_) => <int>[]);
  for (final s in streams) {
    if (s.to >= 0 && s.to < n) feeders[s.to].add(s.from);
  }

  StepRunStatus? own(int i) =>
      stage[i] ? (nodeStatuses[i] ?? StepRunStatus.pending) : sequential[i];
  final open = [
    for (var i = 0; i < n; i++)
      live &&
          (own(i) == StepRunStatus.running || own(i) == StepRunStatus.pending),
  ];
  for (var changed = true; changed;) {
    changed = false;
    for (var i = 0; i < n; i++) {
      if (open[i] ||
          !live ||
          !feeders[i].any((f) => f >= 0 && f < n && open[f])) continue;
      open[i] = true;
      changed = true;
    }
  }

  return [
    for (var i = 0; i < n; i++)
      () {
        final status = nodeStatuses[i];
        if (!stage[i]) return sequential[i];
        if (status == null) {
          if (live) return StepRunStatus.pending;
          return run.status == RunStatus.completed && entered[i]
              ? StepRunStatus.done
              : StepRunStatus.pending;
        }
        if (status == StepRunStatus.done &&
            live &&
            feeders[i].any((f) => f >= 0 && f < n && open[f])) {
          return StepRunStatus.running;
        }
        return status;
      }(),
  ];
}

/// Payload `phaseStreams` to index pairs: both ends listed, no self loops,
/// one per ordered pair.
List<StreamSpec> phaseStreamIndexes(
  List<WorkflowPhaseStream>? streams,
  Map<String, int> index,
) {
  final out = <StreamSpec>[];
  final seen = <String>{};
  for (final s in streams ?? const <WorkflowPhaseStream>[]) {
    final from = index[s.from];
    final to = index[s.to];
    if (from == null || to == null || from == to || seen.contains('$from>$to'))
      continue;
    seen.add('$from>$to');
    out.add(StreamSpec(from, to));
  }
  return out;
}

enum TimelineInk { faint, strong, march }

/// One stream's ink: both ends running is `march`, otherwise `strong` when
/// the target observed nodes (`hasFraction`), else `faint`.
TimelineInk streamInk({
  required StepRunStatus? fromStatus,
  required StepRunStatus? toStatus,
  required bool toHasFraction,
}) {
  if (fromStatus == StepRunStatus.running &&
      toStatus == StepRunStatus.running) {
    return TimelineInk.march;
  }
  return toHasFraction ? TimelineInk.strong : TimelineInk.faint;
}
