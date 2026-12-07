// Port of workflow-timeline/timeline-model.ts.
//
// One pure function folds the bounded display and the `workflowRuns` projection
// into three things: stations (phases), rails (between adjacent stations that
// share an edge) and arcs (non-adjacent edges). Chat card, confirm dialog and
// side list all start here (invariant 1: one model, three consumers).
// No widgets, no time.
//
// Order is DECLARATION order. Back edges are decided by direction (target left
// of source), not by the payload `back` flag.
import 'stage_lamps.dart';
import 'station_observation.dart';
import 'timeline_bands.dart';
import 'timeline_cache.dart';
import 'timeline_holes.dart';
import 'workflow_graph.dart';

export 'stage_lamps.dart' show TimelineInk;
export 'timeline_bands.dart'
    show TimelineRailKind, arcLaneCount, assignArcLanes;

class PhaseNaming {
  const PhaseNaming({required this.id, this.name});
  final String id;
  final String? name;
}

enum TimelineTailStub { open, filled }

class TimelinePillInstance {
  const TimelinePillInstance(
      {required this.siteId, required this.ordinal, this.sessionId});
  final String siteId;
  final int ordinal;
  final String? sessionId;
}

class TimelinePillSlot {
  const TimelinePillSlot({required this.siteId, required this.ordinal});
  final String siteId;
  final int ordinal;
}

class TimelinePill {
  const TimelinePill({
    required this.key,
    required this.lane,
    required this.laneClass,
    required this.status,
    required this.stepIds,
    this.runtimeName,
    this.avatarIndex,
    this.instance,
    this.slot,
    this.workspacePhaseId,
    this.asking = false,
  });

  /// Split participant id (instance card `participant@ordinal`).
  final String key;
  final LaneRef lane;
  final LaneClass laneClass;

  /// Engine-issued runtime name; absent means render the lane display name.
  final String? runtimeName;

  /// Avatar number assigned per agent identity within the workflow.
  final int? avatarIndex;

  /// Null with no run (static pill, identical to pending pixel for pixel).
  final StepRunStatus? status;
  final TimelinePillInstance? instance;

  /// Slot identity: the instance ordinal, or the FUTURE ordinal when not started.
  final TimelinePillSlot? slot;

  /// Script pill handle: opens the whole-run script transcript at this phase.
  /// Mutually exclusive with [slot].
  final String? workspacePhaseId;
  final List<String> stepIds;

  /// Pending escalation question for this instance.
  final bool asking;
}

class TimelineStation {
  TimelineStation({
    required this.id,
    required this.naming,
    required this.pills,
    required this.status,
    required this.visited,
    required this.rounds,
    required this.onLoop,
    required this.track,
    this.fraction,
    this.unlisted,
    this.typing = false,
    this.hole,
    this.fill,
    this.ghost = false,
  });
  final String id;
  final PhaseNaming naming;
  final List<TimelinePill> pills;

  /// Fold of member step statuses; null with no run.
  StepRunStatus? status;
  final bool visited;

  /// Max ordinal of nodes at the station; 0 = not reached.
  final int rounds;

  /// Source or target of a back edge: only these show `loop n`.
  final bool onLoop;
  final int track;

  /// `settled / observed`; null when no node was observed.
  final ({int settled, int observed})? fraction;
  final StationUnlisted? unlisted;

  /// Last unclosed station of a streaming draft.
  final bool typing;
  final TimelineHole? hole;

  /// Fill region this station belongs to.
  final String? fill;

  /// Neighbour of a fill row's draft line: context only, 40% ink.
  final bool ghost;

  TimelineStation copyWith({bool? typing, bool? ghost}) => TimelineStation(
        id: id,
        naming: naming,
        pills: pills,
        status: status,
        visited: visited,
        rounds: rounds,
        onLoop: onLoop,
        track: track,
        fraction: fraction,
        unlisted: unlisted,
        typing: typing ?? this.typing,
        hole: hole,
        fill: fill,
        ghost: ghost ?? this.ghost,
      );
}

class TimelineRail {
  TimelineRail({
    required this.from,
    required this.to,
    required this.ink,
    this.kind,
    this.dashed = false,
  });
  final int from;
  final int to;
  TimelineInk ink;

  /// Null = ordinary segment on a track; fork/merge at band ends, twin across
  /// tracks inside a band, stream between adjacent stations on one track.
  final TimelineRailKind? kind;

  /// Touches an open/waiting hole: drawn dashed.
  final bool dashed;

  TimelineRail shifted(int by) => TimelineRail(
      from: from - by, to: to - by, ink: ink, kind: kind, dashed: dashed);
}

class TimelineArc {
  TimelineArc({
    required this.from,
    required this.to,
    required this.lane,
    required this.ink,
    required this.air,
    this.stream = false,
  });
  final int from;
  final int to;

  /// 0 hugs the track; only arcs that overlap in x take different lanes.
  final int lane;
  TimelineInk ink;

  /// Which track's air the arc is drawn in.
  final int air;
  final bool stream;
}

class TimelineTrack {
  const TimelineTrack(
      {required this.stations, required this.entry, required this.exit});
  final List<int> stations;
  final TimelineInk entry;
  final TimelineInk exit;
}

class TimelineBand {
  const TimelineBand({
    required this.from,
    required this.to,
    required this.tracks,
    this.pred,
    this.join,
  });
  final int from;
  final int to;
  final int? pred;
  final int? join;
  final List<TimelineTrack> tracks;
}

class WorkflowTimelineModel {
  const WorkflowTimelineModel({
    required this.stations,
    required this.rails,
    required this.arcs,
    required this.bands,
    required this.runningIndex,
    required this.live,
    this.draft,
    this.fills = const [],
    this.holeParents,
    this.tailStub,
  });
  final List<TimelineStation> stations;
  final List<TimelineRail> rails;
  final List<TimelineArc> arcs;
  final List<TimelineBand> bands;

  /// Running station (rightmost when several); null if none.
  final int? runningIndex;

  /// A run projection took part (lamps and ink have something to say).
  final bool live;

  /// Streaming draft: count of agents (see draft-scan).
  final ({int agents})? draft;
  final List<TimelineFill> fills;
  final Map<String, String>? holeParents;
  final TimelineTailStub? tailStub;
}

/// Builds (or fetches the shared) timeline model for (graph, run).
/// Giving [holeLabels] bypasses the shared cache (it is keyed by (graph, run)).
WorkflowTimelineModel buildWorkflowTimeline(
  WorkflowGraph input,
  WorkflowRun? run, [
  HoleLabels? holeLabels,
]) {
  if (holeLabels != null) return _compute(input, run, holeLabels);
  return sharedTimelineModel<WorkflowTimelineModel>(
      input, run, () => _compute(input, run, null));
}

WorkflowTimelineModel _compute(
  WorkflowGraph input,
  WorkflowRun? run,
  HoleLabels? holeLabels,
) {
  final held = timelineHoleGraph(withImplicitPhase(input));
  final graph = held.graph;
  final phases = held.phases;
  final index = {for (var i = 0; i < phases.length; i++) phases[i].id: i};
  final members = phaseMembers(graph);
  final holes = holeTable(graph, phases, run, holeLabels, held.parents);
  final overlay = workflowRunOverlay(run, graph);
  final live = liveParticipantView(graph, run);
  final binder = phaseBinder(graph, run);
  final laneRefs = laneRefsById(graph.lanes);
  final sessionByInstance = {
    for (final a in run?.actors ?? const <WorkflowRunActor>[])
      '${a.siteId}@${a.ordinal}': a.sessionId,
  };
  final askingInstances = {
    for (final q
        in run?.pendingQuestions ?? const <WorkflowRunPendingQuestion>[])
      if (q.actorSiteId != null && q.actorOrdinal != null)
        '${q.actorSiteId}@${q.actorOrdinal}',
  };

  // Edges: dedupe by index (self loops and edges to unlisted phases say
  // nothing at this grain), then hand to the band fold.
  final edges = <({int from, int to})>[];
  final seen = <String>{};
  for (final edge in graph.phaseEdges ?? const <WorkflowPhaseEdge>[]) {
    final from = index[edge.from];
    final to = index[edge.to];
    if (from == null || to == null || from == to) continue;
    if (!seen.add('$from>$to')) continue;
    edges.add((from: from, to: to));
  }
  final streams = phaseStreamIndexes(graph.phaseStreams, index);
  final alongsideIndexes = [
    for (final phase in phases)
      [
        for (final id in phase.alongside ?? const <String>[])
          if (index[id] != null) index[id]!,
      ],
  ];
  final folded = foldPhaseBands(phases.length, alongsideIndexes, streams);
  final fold = foldPhaseEdges(phases.length, folded, edges, streams);
  // Stable sort by span (Dart List.sort is not stable).
  final arcPairs = _stableSorted(
      fold.arcs, (a, b) => (a.from - a.to).abs() - (b.from - b.to).abs());
  final onLoop = <int>{};
  for (final arc in arcPairs) {
    if (arc.to >= arc.from || arc.stream) continue;
    for (final end in [arc.from, arc.to]) {
      final band = bandOf(folded, end);
      if (band == null) {
        onLoop.add(end);
      } else {
        for (var i = band.from; i <= band.to; i++) {
          onLoop.add(i);
        }
      }
    }
  }

  final avatarIndexes = <String, int>{};
  final nodeStatuses = <StepRunStatus?>[];
  final entered = <bool>[];
  final hasMembers = <bool>[];
  final stations = <TimelineStation>[];
  for (var i = 0; i < phases.length; i++) {
    final phase = phases[i];
    final memberSteps = members[phase.id] ?? const <WorkflowStep>[];
    final unlisted = stationUnlisted(run, binder, phase.id);
    final observed = observePhase(
      run,
      siteIdsOf(memberSteps),
      phaseEntryFor(run, phase.name),
      (node) => binder.has(phase.id, node.phaseName),
      unlisted,
    );
    final pills = <TimelinePill>[];
    for (final participant in participantsOfPhase(live.graph, phase.id)) {
      final instance = live.instances[participant.id];
      final lane = laneRefs[participant.lane] ??
          LaneRef(
              id: participant.lane, laneClass: laneClassOf(participant.lane));
      final status = run == null
          ? null
          : (participantStatus(
                  participant, overlay.statuses, live.participantStatuses) ??
              StepRunStatus.pending);
      final sessionId = instance == null
          ? null
          : sessionByInstance['${participant.lane}@${instance.ordinal}'];
      final futureOrdinal = (participant.member?.index ?? 0) + 1;
      final slot = run != null && lane.laneClass == LaneClass.agent
          ? TimelinePillSlot(
              siteId: participant.lane,
              ordinal: instance?.ordinal ?? futureOrdinal)
          : null;
      final avatarKey =
          '${participant.lane}@${instance?.ordinal ?? futureOrdinal}';
      if (lane.laneClass == LaneClass.agent &&
          !avatarIndexes.containsKey(avatarKey)) {
        avatarIndexes[avatarKey] = avatarIndexes.length;
      }
      pills.add(TimelinePill(
        avatarIndex:
            lane.laneClass == LaneClass.agent ? avatarIndexes[avatarKey] : null,
        key: participant.id,
        lane: lane,
        laneClass: lane.laneClass,
        runtimeName: instance?.name,
        status: status,
        instance: instance == null
            ? null
            : TimelinePillInstance(
                ordinal: instance.ordinal,
                siteId: participant.lane,
                sessionId: sessionId),
        slot: slot,
        workspacePhaseId: run != null && lane.laneClass == LaneClass.workspace
            ? phase.id
            : null,
        stepIds: [...participant.steps],
        asking: instance != null &&
            askingInstances.contains('${participant.lane}@${instance.ordinal}'),
      ));
    }
    final nodeStatus =
        collapseStatuses([for (final s in memberSteps) s.id], overlay.statuses);
    nodeStatuses.add(nodeStatus);
    entered.add(observed.entered);
    hasMembers.add(memberSteps.isNotEmpty);
    final hole = holes.byPhase[phase.id];
    final waiting = hole?.state == TimelineHoleState.waiting;
    stations.add(TimelineStation(
      id: phase.id,
      naming: PhaseNaming(id: phase.id, name: phase.name),
      pills: pills,
      status: waiting
          ? StepRunStatus.running
          : stationStatus(run, nodeStatus, isCurrentPhase(run, phase.name),
              observed.entered),
      visited: observed.visited || waiting,
      rounds: observed.rounds,
      hole: hole,
      fill: stationFillOf(phase, hole),
      onLoop: onLoop.contains(i),
      track: trackOf(folded, i),
      fraction: observed.observed == 0
          ? null
          : (observed: observed.observed, settled: observed.settled),
      unlisted: unlisted,
    ));
  }

  final staged = stageStatuses(
    alongside: alongsideIndexes,
    entered: entered,
    hasMembers: hasMembers,
    nodeStatuses: nodeStatuses,
    run: run,
    sequential: [for (final s in stations) s.status],
    streams: streams,
  );
  for (var i = 0; i < stations.length; i++) {
    if (stations[i].hole?.state != TimelineHoleState.waiting)
      stations[i].status = staged[i];
  }

  bool visited(int i) => i >= 0 && i < stations.length && stations[i].visited;
  int? runningIndex;
  for (var i = stations.length - 1; i >= 0; i--) {
    if (stations[i].status == StepRunStatus.running) {
      runningIndex = i;
      break;
    }
  }

  TimelineInk streamInkOf(int from, int to) => streamInk(
      fromStatus: stations[from].status,
      toStatus: stations[to].status,
      toHasFraction: stations[to].fraction != null);

  final rails = <TimelineRail>[
    for (final rail in fold.rails)
      TimelineRail(
        from: rail.from,
        to: rail.to,
        ink: rail.kind == TimelineRailKind.stream
            ? streamInkOf(rail.from, rail.to)
            : visited(rail.from) && visited(rail.to)
                ? TimelineInk.strong
                : TimelineInk.faint,
        kind: rail.kind,
        dashed: railTouchesHole(stations, rail.from, rail.to),
      ),
  ];
  final lanes = assignAirLanes(arcPairs);
  final arcs = <TimelineArc>[];
  for (var at = 0; at < arcPairs.length; at++) {
    final arc = arcPairs[at];
    final back = arc.to < arc.from;
    final strong = back
        ? visited(arc.from) && (stations[arc.to].rounds) >= 2
        : visited(arc.from) && visited(arc.to);
    arcs.add(TimelineArc(
      air: arc.air,
      from: arc.from,
      ink: arc.stream
          ? streamInkOf(arc.from, arc.to)
          : strong
              ? TimelineInk.strong
              : TimelineInk.faint,
      lane: lanes[at],
      stream: arc.stream,
      to: arc.to,
    ));
  }

  // Marching edge: into each running station, the most honest of three rules:
  // re-entering back edge > rail entering the station > any arc landing there.
  for (var r = 0; r < stations.length; r++) {
    if (stations[r].status != StepRunStatus.running) continue;
    final entry = bandOf(folded, r)?.from ?? r;
    TimelineArc? reentry;
    for (final arc in arcs) {
      if (!arc.stream &&
          arc.to == entry &&
          arc.from > arc.to &&
          visited(arc.from) &&
          stations[r].rounds >= 2) {
        reentry = arc;
        break;
      }
    }
    if (reentry != null) {
      reentry.ink = TimelineInk.march;
      continue;
    }
    final inbound = rails
        .where((rail) =>
            rail.to == r &&
            rail.kind != TimelineRailKind.twin &&
            rail.kind != TimelineRailKind.stream &&
            visited(rail.from))
        .toList();
    if (inbound.isNotEmpty) {
      for (final rail in inbound) {
        rail.ink = TimelineInk.march;
      }
      continue;
    }
    for (final arc in arcs) {
      if (!arc.stream && arc.to == r && visited(arc.from)) {
        arc.ink = TimelineInk.march;
        break;
      }
    }
  }

  TimelineInk railInk(int from, int to) {
    for (final rail in rails) {
      if (rail.from == from &&
          rail.to == to &&
          rail.kind != TimelineRailKind.twin) {
        return rail.ink;
      }
    }
    return TimelineInk.faint;
  }

  final bands = [
    for (final band in fold.bands)
      TimelineBand(
        from: band.from,
        join: band.join,
        pred: band.pred,
        to: band.to,
        tracks: [
          for (final memberIdx in band.tracks)
            TimelineTrack(
              entry: band.pred == null
                  ? (visited(memberIdx.first)
                      ? TimelineInk.strong
                      : TimelineInk.faint)
                  : railInk(band.pred!, memberIdx.first),
              exit: band.join == null
                  ? (visited(memberIdx.last)
                      ? TimelineInk.strong
                      : TimelineInk.faint)
                  : railInk(memberIdx.last, band.join!),
              stations: [...memberIdx],
            ),
        ],
      ),
  ];

  return WorkflowTimelineModel(
    arcs: arcs,
    bands: bands,
    fills: holes.fills,
    holeParents: holes.parents.isEmpty ? null : holes.parents,
    live: run != null,
    rails: rails,
    runningIndex: runningIndex,
    stations: stations,
    tailStub: tailStubOf(stations),
  );
}

List<T> _stableSorted<T>(List<T> items, int Function(T a, T b) compare) {
  final decorated = [for (var i = 0; i < items.length; i++) (i, items[i])];
  decorated.sort((a, b) {
    final c = compare(a.$2, b.$2);
    return c != 0 ? c : a.$1 - b.$1;
  });
  return [for (final d in decorated) d.$2];
}
