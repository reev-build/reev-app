// Port of workflow-timeline/timeline-holes.ts: holes on the timeline.
// Pure: no widgets, no time. A hole is a phase (id = site id, name = literal).
import 'dart:math' as math;

import 'timeline_model.dart';
import 'workflow_graph.dart';

enum TimelineHoleState { open, waiting, filled }

class TimelineHole {
  const TimelineHole({
    required this.siteId,
    required this.state,
    this.prompt,
    this.tail = false,
    this.since,
    this.filledAt,
    this.filledBy,
  });
  final String siteId;
  final TimelineHoleState state;

  /// Prompt the main agent received (waiting; from `run.holes`).
  final String? prompt;

  /// Script tail: the rail runs 40px past it.
  final bool tail;
  final int? since;
  final int? filledAt;
  final String? filledBy;
}

/// Head left by a phased fill: covers stations `from..to` (indexes).
class TimelineFill {
  const TimelineFill({
    required this.holeId,
    required this.name,
    required this.from,
    required this.to,
    this.filledAt,
  });
  final String holeId;
  final String name;
  final int from;
  final int to;
  final int? filledAt;

  TimelineFill shifted(int by) => TimelineFill(
      holeId: holeId,
      name: name,
      from: from - by,
      to: to - by,
      filledAt: filledAt);
}

/// hole id -> name, supplied for static graphs with no run.
typedef HoleLabels = Map<String, String>;

/// INFERRED: WORKFLOW_HOLE_SITE_ID_PATTERN from @zcode/shared (not in the
/// export). The reference comments give the shape `hole#<8 hex>`.
final RegExp _holeSiteIdPattern = RegExp(r'^hole#[0-9a-f]{8}$');

bool isHoleSiteId(String id) => _holeSiteIdPattern.hasMatch(id);

/// hole id -> enclosing hole id (top-level holes absent).
typedef HoleParents = Map<String, String>;

/// Every hole from `id` outward along the parent table (self first); cycle safe.
List<String> holeAncestors(String id, HoleParents parents) {
  final out = <String>[];
  for (String? cur = id;
      cur != null && !out.contains(cur);
      cur = parents[cur]) {
    if (isHoleSiteId(cur)) out.add(cur);
  }
  return out;
}

bool fillContains(String holeId, String id, HoleParents parents) =>
    holeAncestors(id, parents).contains(holeId);

HoleParents holeParentsOf(WorkflowGraph graph, List<WorkflowPhase> phases) {
  final parents = <String, String>{};
  for (final step in graph.steps) {
    if (step.kind == 'hole' && step.fill != null && step.fill != step.id) {
      parents[step.id] = step.fill!;
    }
  }
  for (final phase in phases) {
    if (isHoleSiteId(phase.id) &&
        phase.fill != null &&
        phase.fill != phase.id) {
      parents[phase.id] = phase.fill!;
    }
  }
  return parents;
}

/// Drops hole phases whose head already represents them: filled, no members,
/// with other stations in their body. Edges through them are stitched.
WorkflowGraph withoutHeadedHolePhases(WorkflowGraph graph) {
  final phases = graph.phases ?? const <WorkflowPhase>[];
  final open = {
    for (final h in graph.holes ?? const <WorkflowDisplayHole>[]) h.siteId
  };
  final withMembers = {
    for (final s in graph.steps)
      if (s.phase != null) s.phase!,
  };
  final parents = holeParentsOf(graph, phases);
  final hidden = <String>{
    for (final hole in phases)
      if (isHoleSiteId(hole.id) &&
          !open.contains(hole.id) &&
          !withMembers.contains(hole.id) &&
          phases.any((p) =>
              p.id != hole.id &&
              p.fill != null &&
              fillContains(hole.id, p.fill!, parents)))
        hole.id,
  };
  if (hidden.isEmpty) return graph;
  var edges = [...(graph.phaseEdges ?? const <WorkflowPhaseEdge>[])];
  for (final id in hidden) {
    final into = edges.where((e) => e.to == id && e.from != id).toList();
    final out = edges.where((e) => e.from == id && e.to != id).toList();
    edges = edges.where((e) => e.from != id && e.to != id).toList();
    for (final a in into) {
      for (final b in out) {
        edges.add(WorkflowPhaseEdge(from: a.from, to: b.to, back: b.back));
      }
    }
  }
  final seen = <String>{};
  final phaseEdges = [
    for (final e in edges)
      if (seen.add('${e.from}>${e.to}>${e.back ? 1 : 0}')) e,
  ];
  return WorkflowGraph(
    steps: graph.steps,
    lanes: graph.lanes,
    participants: graph.participants,
    handoffs: graph.handoffs,
    phases: [
      for (final p in phases)
        if (!hidden.contains(p.id))
          p.alongside == null
              ? p
              : p.copyWith(alongside: [
                  for (final id in p.alongside!)
                    if (!hidden.contains(id)) id,
                ]),
    ],
    phaseEdges: phaseEdges,
    phaseStreams: graph.phaseStreams,
    holes: graph.holes,
    exits: graph.exits,
    sink: graph.sink,
  );
}

class TimelineHoleGraph {
  const TimelineHoleGraph(this.graph, this.phases, this.parents);
  final WorkflowGraph graph;
  final List<WorkflowPhase> phases;
  final HoleParents parents;
}

/// Graph the timeline builds from; the parent table is computed BEFORE the
/// contraction so nesting stays intact.
TimelineHoleGraph timelineHoleGraph(WorkflowGraph full) {
  final graph = withoutHeadedHolePhases(full);
  return TimelineHoleGraph(graph, graph.phases ?? const [],
      holeParentsOf(full, full.phases ?? const []));
}

/// Which fill region a station belongs to.
String? stationFillOf(WorkflowPhase phase, TimelineHole? hole) =>
    hole?.state == TimelineHoleState.filled ? phase.id : phase.fill;

class HoleTable {
  const HoleTable(this.byPhase, this.fills, this.parents);
  final Map<String, TimelineHole> byPhase;
  final List<TimelineFill> fills;
  final HoleParents parents;
}

HoleTable holeTable(
  WorkflowGraph graph,
  List<WorkflowPhase> phases,
  WorkflowRun? run,
  HoleLabels? labels, [
  HoleParents? parentsIn,
]) {
  final parents = parentsIn ?? holeParentsOf(graph, phases);
  final runHoles = {
    for (final h in run?.holes ?? const <WorkflowRunHole>[]) h.siteId: h
  };
  final index = {for (var i = 0; i < phases.length; i++) phases[i].id: i};
  final byPhase = <String, TimelineHole>{};
  final open = <String>{};
  for (final hole in graph.holes ?? const <WorkflowDisplayHole>[]) {
    open.add(hole.siteId);
    final live = runHoles[hole.siteId];
    final waiting = live?.state == RunHoleState.waiting;
    byPhase[hole.siteId] = TimelineHole(
      siteId: hole.siteId,
      state: waiting ? TimelineHoleState.waiting : TimelineHoleState.open,
      tail: hole.tail,
      since: waiting ? live!.since : null,
      prompt: waiting ? live!.prompt : null,
    );
  }
  final filled = <String>{};
  for (final h in runHoles.values) {
    if (h.state == RunHoleState.filled) filled.add(h.siteId);
  }
  for (final phase in phases) {
    if (phase.fill != null) filled.addAll(holeAncestors(phase.fill!, parents));
    if (isHoleSiteId(phase.id)) filled.add(phase.id);
  }
  for (final step in graph.steps) {
    if (step.fill != null) filled.addAll(holeAncestors(step.fill!, parents));
  }
  filled.removeAll(open);

  final fills = <TimelineFill>[];
  final last = phases.length - 1;
  for (final holeId in filled) {
    final live = runHoles[holeId];
    final label = labels?[holeId];
    final own = index[holeId];
    final body = <int>[
      for (var i = 0; i < phases.length; i++)
        if (phases[i].fill != null &&
            fillContains(holeId, phases[i].fill!, parents))
          i,
    ];
    if (own != null) {
      byPhase[holeId] = TimelineHole(
        siteId: holeId,
        state: TimelineHoleState.filled,
        tail: own == last && body.isEmpty,
        filledAt: live?.filledAt,
        filledBy: live?.filledBy,
      );
    }
    if (body.isEmpty) continue;
    final minBody = body.reduce(math.min);
    final from = own != null && own == minBody - 1 ? own : minBody;
    fills.add(TimelineFill(
      holeId: holeId,
      name: live?.name ?? label ?? holeId,
      from: from,
      to: body.reduce(math.max),
      filledAt: live?.filledAt,
    ));
  }
  int depth(String id) => holeAncestors(id, parents).length;
  // Stable sort: same-start outer first (longer span, then shallower depth).
  final decorated = [for (var i = 0; i < fills.length; i++) (i, fills[i])];
  decorated.sort((a, b) {
    final l = a.$2, r = b.$2;
    final c = l.from - r.from;
    if (c != 0) return c;
    final d = r.to - l.to;
    if (d != 0) return d;
    final e = depth(l.holeId) - depth(r.holeId);
    return e != 0 ? e : a.$1 - b.$1;
  });
  return HoleTable(byPhase, [for (final d in decorated) d.$2], parents);
}

/// Tail hole: open/waiting -> dashed stub 40px fading; filled -> 40px room.
TimelineTailStub? tailStubOf(List<TimelineStation> stations) {
  if (stations.isEmpty) return null;
  final hole = stations.last.hole;
  if (hole == null || !hole.tail) return null;
  return hole.state == TimelineHoleState.filled
      ? TimelineTailStub.filled
      : TimelineTailStub.open;
}

/// Rails touching an open/waiting hole are dashed: not code yet.
bool railTouchesHole(List<TimelineStation> stations, int from, int to) {
  bool at(int i) {
    if (i < 0 || i >= stations.length) return false;
    final s = stations[i].hole?.state;
    return s == TimelineHoleState.open || s == TimelineHoleState.waiting;
  }

  return at(from) || at(to);
}

/// Fill row's draft phase line: the fill's stations at full ink plus one ghost
/// neighbour (40%) on each side. Arcs, bands and run state never carry over.
WorkflowTimelineModel? narrowTimelineToFill(
    WorkflowTimelineModel model, String holeId) {
  TimelineFill? fill;
  for (final f in model.fills) {
    if (f.holeId == holeId) {
      fill = f;
      break;
    }
  }
  int from, to;
  if (fill != null) {
    from = fill.from;
    to = fill.to;
  } else {
    final own = model.stations.indexWhere((s) =>
        s.hole?.siteId == holeId && s.hole!.state == TimelineHoleState.filled);
    if (own < 0) return null;
    from = own;
    to = own;
  }
  final start = math.max(0, from - 1);
  final end = math.min(model.stations.length - 1, to + 1);
  final stations = <TimelineStation>[
    for (var at = start; at <= end; at++)
      model.stations[at].copyWith(
        typing: false,
        ghost: at < from || at > to,
      ),
  ];
  final rails = <TimelineRail>[
    for (final rail in model.rails)
      if (rail.kind == null &&
          rail.from >= start &&
          rail.to <= end &&
          rail.to == rail.from + 1)
        rail.shifted(start),
  ];
  final includesLast = end == model.stations.length - 1;
  return WorkflowTimelineModel(
    stations: stations,
    rails: rails,
    arcs: const [],
    bands: const [],
    runningIndex: null,
    live: false,
    fills: fill == null ? const [] : [fill.shifted(start)],
    tailStub: includesLast ? model.tailStub : null,
  );
}
