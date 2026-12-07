// Port of workflow-timeline/station-observation.ts. Pure.
import 'workflow_graph.dart';

class ObservedPhase {
  ObservedPhase({
    this.visited = false,
    this.rounds = 0,
    this.settled = 0,
    this.observed = 0,
    this.entered = false,
  });
  bool visited;
  int rounds;
  int settled;
  int observed;

  /// Control flow entered the station (`run.phases` has its entry).
  bool entered;
}

/// Out-of-table items spent at a station (`run.unlistedByPhase`).
class StationUnlisted {
  const StationUnlisted({
    required this.actors,
    required this.settled,
    required this.failed,
    required this.nodesSettled,
  });
  final int actors;
  final int settled;
  final int failed;
  final int nodesSettled;
}

/// The unlisted bucket bound by birth-phase stamp, same `phaseBinder` as pills.
StationUnlisted? stationUnlisted(
    WorkflowRun? run, PhaseBinder binder, String phaseId) {
  final buckets = run?.unlistedByPhase;
  if (buckets == null) return null;
  var actors = 0, settled = 0, failed = 0, nodesSettled = 0;
  for (final b in buckets) {
    if (!binder.has(phaseId, b.phaseName)) continue;
    actors += b.actors;
    settled += b.actorsSettled ?? 0;
    failed += b.actorsFailed ?? 0;
    nodesSettled += b.settled;
  }
  if (actors == 0 && settled == 0 && nodesSettled == 0) return null;
  return StationUnlisted(
      actors: actors,
      settled: settled,
      failed: failed,
      nodesSettled: nodesSettled);
}

/// A station's entry record: exact name first, then the 128-char prefix rule.
WorkflowRunPhaseEntry? phaseEntryFor(WorkflowRun? run, String? name) {
  final entries = run?.phases;
  if (entries == null || name == null) return null;
  for (final e in entries) {
    if (e.name == name) return e;
  }
  for (final e in entries) {
    if (phaseNameMatches(name, e.name)) return e;
  }
  return null;
}

/// Site ids of member steps: `source ?? id`.
Set<String> siteIdsOf(List<WorkflowStep> steps) =>
    {for (final s in steps) s.source ?? s.id};

/// Nodes observed at a station: site match plus the instance birth stamp
/// (`belongs`), so re-entered sites do not inflate counts k times.
ObservedPhase observePhase(
  WorkflowRun? run,
  Set<String> siteIds,
  WorkflowRunPhaseEntry? entry,
  bool Function(WorkflowRunNode node) belongs,
  StationUnlisted? unlisted,
) {
  final result = ObservedPhase();
  if (run == null) return result;
  for (final node in run.nodes) {
    if (!siteIds.contains(node.siteId) || !belongs(node)) continue;
    result.visited = true;
    result.observed += 1;
    if (node.ordinal > result.rounds) result.rounds = node.ordinal;
    if (node.phase == 'settled') result.settled += 1;
  }
  result.observed += unlisted?.nodesSettled ?? 0;
  result.settled += unlisted?.nodesSettled ?? 0;
  if (entry != null) {
    result.entered = true;
    result.visited = true;
    if (entry.rounds > result.rounds) result.rounds = entry.rounds;
  }
  return result;
}
