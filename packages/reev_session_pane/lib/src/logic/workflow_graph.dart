// Port of workflow-graph/{types,run-status,instance-phases,phase-name,
// phase-model,lane-name,participant-model}.ts.
// INFERRED: @zcode/shared payload shapes (WorkflowRunState, causality graph)
// are read from usage in the originals; name-pattern.ts is the real source (head/tail).

const String workspaceLaneId = 'workspace';
const String unknownLaneId = 'unknown';
const String mainLaneId = 'main';
const String sinkNodeId = 'sink';
const String unphasedPhaseId = 'unphased';
const String implicitPhaseId = 'workflow';
const int displayPhaseNameBound = 128;

enum StepRunStatus { pending, running, done, failed }

typedef StepStatusTable = Map<String, StepRunStatus>;

enum LaneClass { agent, workspace, unresolved }

LaneClass laneClassOf(String laneId) {
  if (laneId == workspaceLaneId) return LaneClass.workspace;
  if (laneId == unknownLaneId) return LaneClass.unresolved;
  return LaneClass.agent;
}

bool isSyntheticLaneId(String id) =>
    id == workspaceLaneId || id == unknownLaneId || id == mainLaneId;

/// name-pattern.ts: {head?, tail?}, rendered `head…tail`.
class NamePattern {
  const NamePattern({this.head, this.tail});
  final String? head;
  final String? tail;
}

String? formatNamePattern(NamePattern? p) {
  if (p == null) return null;
  final head = p.head ?? '';
  final tail = p.tail ?? '';
  if (head.isEmpty && tail.isEmpty) return null;
  return '$head\u2026$tail';
}

class WorkflowStep {
  const WorkflowStep({
    required this.id,
    required this.kind,
    required this.lane,
    this.phase,
    this.source,
    this.repeat,
    this.fill,
    this.label,
    this.labelPattern,
    this.line,
    this.column,
  });
  final String id;
  final String kind;
  final String lane;
  final String? phase;
  final String? source;
  final Object? repeat;

  /// Hole fill that wrote this step (display `fill`).
  final String? fill;

  /// Display label of the step (ask text / read target).
  final String? label;

  /// Static name shape when the label fell back (display `labelPattern`).
  final NamePattern? labelPattern;

  /// 1-based script position (display `line`/`column`); absent when the
  /// producer could not place the site.
  final int? line;
  final int? column;

  /// The position is inherited from the site this step was expanded from
  /// (display `source` set on a may-set lane copy), so it is approximate.
  bool get locationIsApproximate => source != null;
}

class WorkflowLane {
  const WorkflowLane(
      {required this.id, this.name, this.namePattern, this.line, this.column});
  final String id;
  final String? name;
  final NamePattern? namePattern;

  /// 1-based script position of the lane declaration (display `line`/`column`).
  final int? line;
  final int? column;
}

class ParticipantMember {
  const ParticipantMember({required this.index, required this.of});
  final int index;
  final int of;
}

class WorkflowParticipant {
  const WorkflowParticipant({
    required this.id,
    required this.lane,
    required this.phase,
    required this.steps,
    this.many,
    this.member,
  });
  final String id;
  final String lane;
  final String phase;
  final List<String> steps;
  final bool? many;
  final ParticipantMember? member;

  WorkflowParticipant copyWith(
          {String? id, String? phase, bool clearMany = false}) =>
      WorkflowParticipant(
        id: id ?? this.id,
        lane: lane,
        phase: phase ?? this.phase,
        steps: steps,
        many: clearMany ? null : many,
        member: member,
      );
}

class WorkflowHandoff {
  const WorkflowHandoff({required this.from, required this.to});
  final String from;
  final String to;
}

class WorkflowPhase {
  const WorkflowPhase(
      {required this.id,
      this.name,
      this.alongside,
      this.fill,
      this.line,
      this.column});
  final String id;
  final String? name;

  /// 1-based script position of the phase marker (display `line`/`column`).
  final int? line;
  final int? column;

  /// Phase ids that run alongside this one (display `alongside`).
  final List<String>? alongside;

  /// Hole id whose fill wrote this phase (display `fill`).
  final String? fill;

  WorkflowPhase copyWith({List<String>? alongside}) => WorkflowPhase(
      id: id,
      name: name,
      alongside: alongside ?? this.alongside,
      fill: fill,
      line: line,
      column: column);
}

class WorkflowPhaseEdge {
  const WorkflowPhaseEdge(
      {required this.from, required this.to, this.back = false});
  final String from;
  final String to;
  final bool back;
}

class WorkflowPhaseStream {
  const WorkflowPhaseStream({required this.from, required this.to});
  final String from;
  final String to;
}

/// An open hole listed by the display payload (`holes[]`).
class WorkflowDisplayHole {
  const WorkflowDisplayHole(
      {required this.siteId,
      this.name,
      this.type,
      this.phase,
      this.tail = false});
  final String siteId;

  /// Literal hole name (display `name`).
  final String? name;

  /// The hole's type source text (display `type`).
  final String? type;

  /// The hole's own phase id (display `phase`).
  final String? phase;
  final bool tail;
}

class WorkflowGraph {
  const WorkflowGraph({
    this.steps = const [],
    this.lanes = const [],
    this.participants = const [],
    this.handoffs = const [],
    this.phases,
    this.phaseEdges,
    this.phaseStreams,
    this.holes,
    this.exits,
    this.sink,
    this.truncated = false,
  });
  final List<WorkflowStep> steps;
  final List<WorkflowLane> lanes;
  final List<WorkflowParticipant> participants;
  final List<WorkflowHandoff> handoffs;
  final List<WorkflowPhase>? phases;
  final List<WorkflowPhaseEdge>? phaseEdges;
  final List<WorkflowPhaseStream>? phaseStreams;
  final List<WorkflowDisplayHole>? holes;
  final List<String>? exits;

  /// Display `sink`: phase ids the control flow may end in (array per the
  /// share validator).
  final List<String>? sink;

  /// Display `causalityGraph.truncated`: the graph was bounded and entries
  /// were omitted.
  final bool truncated;

  WorkflowGraph copyWith({
    List<WorkflowStep>? steps,
    List<WorkflowParticipant>? participants,
    List<WorkflowHandoff>? handoffs,
    List<WorkflowPhase>? phases,
    List<WorkflowPhaseEdge>? phaseEdges,
    List<String>? exits,
  }) =>
      WorkflowGraph(
        steps: steps ?? this.steps,
        lanes: lanes,
        participants: participants ?? this.participants,
        handoffs: handoffs ?? this.handoffs,
        phases: phases ?? this.phases,
        phaseEdges: phaseEdges ?? this.phaseEdges,
        phaseStreams: phaseStreams,
        holes: holes,
        exits: exits ?? this.exits,
        sink: sink,
        truncated: truncated,
      );
}

enum RunStatus { pending, running, completed, errored, stopped }

class WorkflowRunNode {
  const WorkflowRunNode({
    required this.siteId,
    required this.phase,
    this.ordinal = 1,
    this.outcome,
    this.actorSiteId,
    this.actorOrdinal,
    this.phaseName,
  });
  final String siteId;
  final String phase;
  final int ordinal;
  final String? outcome;
  final String? actorSiteId;
  final int? actorOrdinal;
  final String? phaseName;
}

class WorkflowRunActor {
  const WorkflowRunActor({
    required this.siteId,
    required this.ordinal,
    this.name,
    this.phaseName,
    this.sessionId,
    this.status,
    this.model,
  });
  final String siteId;
  final int ordinal;
  final String? name;
  final String? phaseName;
  final String? sessionId;

  /// Actor status string from the run projection (`running`, ...). INFERRED.
  final String? status;

  /// Canonical model string when the persona named one.
  final String? model;
}

/// `run.phases[]` entry: control flow entered a phase `rounds` times.
class WorkflowRunPhaseEntry {
  const WorkflowRunPhaseEntry({required this.name, this.rounds = 1});
  final String name;
  final int rounds;
}

enum RunHoleState { waiting, filled }

/// `run.holes[]`.
class WorkflowRunHole {
  const WorkflowRunHole({
    required this.siteId,
    required this.state,
    this.name,
    this.prompt,
    this.since,
    this.filledAt,
    this.filledBy,
  });
  final String siteId;
  final RunHoleState state;
  final String? name;
  final String? prompt;
  final int? since;
  final int? filledAt;
  final String? filledBy;
}

/// `run.unlistedByPhase[]` bucket.
class WorkflowRunUnlistedBucket {
  const WorkflowRunUnlistedBucket({
    this.phaseName,
    this.actors = 0,
    this.actorsSettled,
    this.actorsFailed,
    this.settled = 0,
  });
  final String? phaseName;
  final int actors;
  final int? actorsSettled;
  final int? actorsFailed;
  final int settled;
}

class WorkflowRunPendingQuestion {
  const WorkflowRunPendingQuestion({this.actorSiteId, this.actorOrdinal});
  final String? actorSiteId;
  final int? actorOrdinal;
}

class WorkflowRun {
  const WorkflowRun({
    required this.status,
    this.stopReason,
    this.nodes = const [],
    this.actors = const [],
    this.currentPhase,
    this.phases,
    this.holes = const [],
    this.unlistedByPhase,
    this.pendingQuestions = const [],
    this.subagentModel,
    this.concurrencyLimit,
    this.concurrencyCeiling,
    this.supersededBy,
    this.resumable,
    this.spentTokens = 0,
    this.artifactCount = 0,
  });
  final RunStatus status;
  final String? stopReason;
  final List<WorkflowRunNode> nodes;
  final List<WorkflowRunActor> actors;
  final String? currentPhase;
  final List<WorkflowRunPhaseEntry>? phases;
  final List<WorkflowRunHole> holes;
  final List<WorkflowRunUnlistedBucket>? unlistedByPhase;
  final List<WorkflowRunPendingQuestion> pendingQuestions;

  /// Canonical `providerId/modelId[\$level]` of the run's subagent model.
  final String? subagentModel;

  /// `run.concurrency.limit`: the run's own bound.
  final int? concurrencyLimit;

  /// `run.concurrencyCeiling`: the default concurrency D (always sent at start).
  final int? concurrencyCeiling;
  final String? supersededBy;

  /// `run.resumable`: a state BIT from the CLI; present-and-true means the
  /// run can continue. Never derived from status (stopped does not imply
  /// resumable). WorkflowCardChrome.tsx run param.
  final bool? resumable;

  /// `run.usage.spentTokens`.
  final int spentTokens;

  /// `run.artifacts.length`.
  final int artifactCount;
}

// ---------------- phase-name ----------------

String phaseDisplayName(
  WorkflowPhase phase,
  String Function(String id) formatMessage,
) {
  if (phase.name != null) return phase.name!;
  if (phase.id == unphasedPhaseId) {
    return formatMessage('chat.toolCall.workflow.graph.phase.unphased');
  }
  if (phase.id == implicitPhaseId) {
    return formatMessage('chat.toolCall.workflow.graph.phase.workflow');
  }
  return phase.id;
}

bool phaseNameMatches(String? displayName, String? runtimeName) {
  if (displayName == null || runtimeName == null) return false;
  if (displayName == runtimeName) return true;
  return displayName.length >= displayPhaseNameBound &&
      runtimeName.startsWith(displayName);
}

// ---------------- instance-phases ----------------

bool runHasPhaseVocabulary(WorkflowRun? run) {
  if (run == null) return false;
  return run.actors.any((a) => a.phaseName != null) ||
      run.nodes.any((n) => n.phaseName != null);
}

Set<String> phasesOf(
    String? phaseName, WorkflowGraph graph, bool runHasVocabulary) {
  final phases = graph.phases ?? const <WorkflowPhase>[];
  Set<String> all() => phases.map((p) => p.id).toSet();
  if (phaseName == null && !runHasVocabulary) return all();
  final matched = phases
      .where((p) => phaseName == null
          ? p.name == null
          : phaseNameMatches(p.name, phaseName))
      .toList();
  return matched.isEmpty ? all() : matched.map((p) => p.id).toSet();
}

class PhaseBinder {
  PhaseBinder._(this._graph, this._vocabulary)
      : _ungrouped = (_graph.phases ?? const []).isEmpty;
  final WorkflowGraph _graph;
  final bool _vocabulary;
  final bool _ungrouped;
  final Map<String?, Set<String>> _cache = {};

  Set<String> phasesOfName(String? phaseName) => _cache.putIfAbsent(
      phaseName, () => phasesOf(phaseName, _graph, _vocabulary));

  bool has(String phaseId, String? phaseName) =>
      _ungrouped || phasesOfName(phaseName).contains(phaseId);
}

PhaseBinder phaseBinder(WorkflowGraph graph, WorkflowRun? run) =>
    PhaseBinder._(graph, runHasPhaseVocabulary(run));

// ---------------- run-status ----------------

StepRunStatus statusOfRunNode(WorkflowRunNode node) {
  switch (node.phase) {
    case 'executing':
    case 'repairing':
    case 'nudged':
      return StepRunStatus.running;
    case 'settled':
      return node.outcome == 'failed' || node.outcome == 'cancelled'
          ? StepRunStatus.failed
          : StepRunStatus.done;
    default:
      return StepRunStatus.pending;
  }
}

StepRunStatus? aggregateRunStatuses(List<StepRunStatus> statuses) {
  if (statuses.isEmpty) return null;
  if (statuses.contains(StepRunStatus.running)) return StepRunStatus.running;
  final queued = statuses.contains(StepRunStatus.pending);
  final settled =
      statuses.any((s) => s == StepRunStatus.done || s == StepRunStatus.failed);
  if (queued) return settled ? StepRunStatus.running : StepRunStatus.pending;
  return statuses.contains(StepRunStatus.failed)
      ? StepRunStatus.failed
      : StepRunStatus.done;
}

class WorkflowRunOverlay {
  const WorkflowRunOverlay(this.statuses, this.animatedEdges);
  final StepStatusTable statuses;
  final bool animatedEdges;
}

class _Target {
  _Target(this.instances, {this.lane, this.phase});
  final List<StepRunStatus> instances;
  final String? lane;
  final String? phase;
}

WorkflowRunOverlay workflowRunOverlay(WorkflowRun? run, WorkflowGraph graph) {
  if (run == null) return const WorkflowRunOverlay({}, false);
  final byStepId = <String, List<StepRunStatus>>{};
  final targetsBySite = <String, List<_Target>>{};
  for (final step in graph.steps) {
    final instances = <StepRunStatus>[];
    byStepId[step.id] = instances;
    final target = _Target(instances,
        lane: step.source == null ? null : step.lane, phase: step.phase);
    targetsBySite.putIfAbsent(step.source ?? step.id, () => []).add(target);
  }
  final binder = phaseBinder(graph, run);
  for (final node in run.nodes) {
    final targets = targetsBySite[node.siteId];
    if (targets == null) continue;
    final status = statusOfRunNode(node);
    for (final t in targets) {
      if (t.lane != null &&
          node.actorSiteId != null &&
          node.actorSiteId != t.lane) {
        continue;
      }
      if (t.phase != null && !binder.has(t.phase!, node.phaseName)) continue;
      t.instances.add(status);
    }
  }
  final statuses = <String, StepRunStatus>{};
  var anyRunning = false;
  byStepId.forEach((id, list) {
    final s = aggregateRunStatuses(list);
    if (s == null) return;
    statuses[id] = s;
    if (s == StepRunStatus.running) anyRunning = true;
  });
  return WorkflowRunOverlay(statuses, anyRunning);
}

List<WorkflowRunActor> workflowRunActorsForLane(
    WorkflowRun? run, String laneId) {
  if (run == null || isSyntheticLaneId(laneId)) return const [];
  final out = run.actors.where((a) => a.siteId == laneId).toList()
    ..sort((a, b) => a.ordinal.compareTo(b.ordinal));
  return out;
}

// ---------------- run-status-presentation ----------------

const workflowRunStopReasons = [
  'user',
  'model',
  'provider',
  'interrupted',
  'superseded'
];

String? readWorkflowRunStopReason(WorkflowRun run) {
  if (run.status != RunStatus.stopped) return null;
  final r = run.stopReason;
  return r != null && workflowRunStopReasons.contains(r) ? r : null;
}

String workflowRunStopReasonMessageId(String reason) =>
    'chat.toolCall.workflow.run.stopReason.$reason';

bool isWorkflowRunSuperseded(WorkflowRun run) =>
    readWorkflowRunStopReason(run) == 'superseded';

// ---------------- lane-name ----------------

class LaneNaming {
  const LaneNaming({
    required this.laneClass,
    this.name,
    this.namePattern,
    this.anonymousIndex,
  });
  final LaneClass laneClass;
  final String? name;
  final NamePattern? namePattern;
  final int? anonymousIndex;
}

class LaneRef extends LaneNaming {
  const LaneRef({
    required this.id,
    required super.laneClass,
    super.name,
    super.namePattern,
    super.anonymousIndex,
  });
  final String id;
}

String laneDisplayName(
  LaneNaming lane,
  String Function(String id, {Map<String, Object>? values}) formatMessage,
) {
  switch (lane.laneClass) {
    case LaneClass.unresolved:
      return formatMessage('chat.toolCall.workflow.graph.lane.unresolved');
    case LaneClass.workspace:
      return formatMessage('chat.toolCall.workflow.graph.lane.script');
    case LaneClass.agent:
      break;
  }
  if (lane.name != null) return lane.name!;
  final patterned = formatNamePattern(lane.namePattern);
  if (patterned != null) return patterned;
  return lane.anonymousIndex == null
      ? formatMessage('chat.toolCall.workflow.graph.lane.anonymous')
      : formatMessage('chat.toolCall.workflow.graph.lane.anonymousIndexed',
          values: {'index': lane.anonymousIndex!});
}

Map<String, int> _anonymousLaneIndexes(List<WorkflowLane> lanes) {
  final anonymous = lanes
      .where((l) =>
          l.name == null &&
          formatNamePattern(l.namePattern) == null &&
          laneClassOf(l.id) == LaneClass.agent &&
          l.id != mainLaneId)
      .toList();
  if (anonymous.length < 2) return const {};
  return {for (var i = 0; i < anonymous.length; i++) anonymous[i].id: i + 1};
}

Map<String, LaneRef> laneRefsById(List<WorkflowLane> lanes) {
  final idx = _anonymousLaneIndexes(lanes);
  return {
    for (final l in lanes)
      l.id: LaneRef(
        id: l.id,
        laneClass: laneClassOf(l.id),
        name: l.name,
        namePattern: l.namePattern,
        anonymousIndex: idx[l.id],
      ),
  };
}

// ---------------- phase-model + participant-model ----------------

bool hasPhaseVocabulary(WorkflowGraph g) =>
    g.phases != null && g.phases!.isNotEmpty;

WorkflowGraph withImplicitPhase(WorkflowGraph graph) {
  if (hasPhaseVocabulary(graph)) return graph;
  return WorkflowGraph(
    steps: [
      for (final s in graph.steps)
        WorkflowStep(
            id: s.id,
            kind: s.kind,
            lane: s.lane,
            phase: implicitPhaseId,
            source: s.source,
            repeat: s.repeat,
            fill: s.fill,
            label: s.label,
            labelPattern: s.labelPattern,
            line: s.line,
            column: s.column),
    ],
    lanes: graph.lanes,
    participants: [
      for (final p in graph.participants) p.copyWith(phase: implicitPhaseId),
    ],
    handoffs: graph.handoffs,
    phases: const [WorkflowPhase(id: implicitPhaseId)],
    phaseEdges: const [],
    exits: graph.sink != null && graph.sink!.isNotEmpty
        ? const [implicitPhaseId]
        : const [],
    sink: graph.sink,
  );
}

Map<String, List<WorkflowStep>> phaseMembers(WorkflowGraph graph) {
  final m = <String, List<WorkflowStep>>{
    for (final p in graph.phases ?? const <WorkflowPhase>[]) p.id: [],
  };
  for (final s in graph.steps) {
    if (s.phase == null) continue;
    m[s.phase!]?.add(s);
  }
  return m;
}

StepRunStatus? collapseStatuses(List<String> ids, StepStatusTable? statuses) {
  if (statuses == null) return null;
  final values = <StepRunStatus>[
    for (final id in ids)
      if (statuses[id] != null) statuses[id]!,
  ];
  return aggregateRunStatuses(values);
}

StepRunStatus? collapsePhaseStatus(
        List<WorkflowStep> members, StepStatusTable? statuses) =>
    collapseStatuses([for (final s in members) s.id], statuses);

WorkflowPhase? findPhase(WorkflowGraph g, String id) {
  for (final p in g.phases ?? const <WorkflowPhase>[]) {
    if (p.id == id) return p;
  }
  return null;
}

List<WorkflowParticipant> participantsOfPhase(
        WorkflowGraph g, String phaseId) =>
    [
      for (final p in g.participants)
        if (p.phase == phaseId && p.lane != mainLaneId) p,
    ];

WorkflowParticipant? participantById(WorkflowGraph g, String id) {
  for (final p in g.participants) {
    if (p.id == id) return p;
  }
  return null;
}

List<WorkflowHandoff> handoffsWithin(WorkflowGraph g, Set<String> ids) => [
      for (final e in g.handoffs)
        if (ids.contains(e.from) && ids.contains(e.to)) e,
    ];

({List<WorkflowHandoff> incoming, List<WorkflowHandoff> outgoing})
    handoffsAround(WorkflowGraph g, String id) => (
          incoming: [
            for (final e in g.handoffs)
              if (e.to == id) e
          ],
          outgoing: [
            for (final e in g.handoffs)
              if (e.from == id) e
          ],
        );

({int asks, int reads}) participantCounts(
    WorkflowGraph g, WorkflowParticipant p) {
  final kinds = {for (final s in g.steps) s.id: s.kind};
  var asks = 0, reads = 0;
  for (final id in p.steps) {
    final k = kinds[id];
    if (k == 'hole') continue;
    if (k == 'world-read') {
      reads++;
    } else {
      asks++;
    }
  }
  return (asks: asks, reads: reads);
}

bool participantRepeats(WorkflowGraph g, WorkflowParticipant p) {
  final repeating = {
    for (final s in g.steps)
      if (s.repeat != null) s.id,
  };
  return p.steps.any(repeating.contains);
}

StepRunStatus? participantStatus(
  WorkflowParticipant p,
  StepStatusTable? statuses, [
  Map<String, StepRunStatus>? participantStatuses,
]) =>
    participantStatuses?[p.id] ?? collapseStatuses(p.steps, statuses);

List<WorkflowPhase> participantAlsoIn(WorkflowGraph g, WorkflowParticipant p) {
  final phases = {
    for (final o in g.participants)
      if (o.lane == p.lane && o.phase != p.phase) o.phase,
  };
  return [
    for (final ph in g.phases ?? const <WorkflowPhase>[])
      if (phases.contains(ph.id)) ph
  ];
}

String instanceCardId(String participantId, int ordinal) =>
    '$participantId@$ordinal';

class ParticipantInstance {
  const ParticipantInstance({
    required this.participant,
    required this.ordinal,
    this.name,
    this.bound = false,
  });
  final String participant;
  final int ordinal;
  final String? name;
  final bool bound;
}

class LiveParticipantView {
  const LiveParticipantView(
      this.graph, this.participantStatuses, this.instances);
  final WorkflowGraph graph;
  final Map<String, StepRunStatus> participantStatuses;
  final Map<String, ParticipantInstance> instances;
}

String _actorKey(String siteId, int ordinal) => '$siteId\u0000$ordinal';

LiveParticipantView liveParticipantView(WorkflowGraph graph, WorkflowRun? run) {
  if (run == null) return LiveParticipantView(graph, const {}, const {});
  final siteOf = {for (final s in graph.steps) s.id: s.source ?? s.id};
  final binder = phaseBinder(graph, run);
  // run index (one pass)
  final nodesByActor = <String, List<WorkflowRunNode>>{};
  for (final n in run.nodes) {
    if (n.actorSiteId == null || n.actorOrdinal == null) continue;
    nodesByActor
        .putIfAbsent(_actorKey(n.actorSiteId!, n.actorOrdinal!), () => [])
        .add(n);
  }
  final actorsBySite = <String, List<WorkflowRunActor>>{};
  for (final a in run.actors) {
    actorsBySite.putIfAbsent(a.siteId, () => []).add(a);
  }
  for (final l in actorsBySite.values) {
    l.sort((a, b) => a.ordinal.compareTo(b.ordinal));
  }

  Set<String> sitesOf(WorkflowParticipant p) =>
      {for (final id in p.steps) siteOf[id] ?? id};

  List<WorkflowRunActor> instancesOfCard(
      WorkflowParticipant p, Set<String> sites) {
    final claimed = <WorkflowRunActor>[];
    for (final actor in actorsBySite[p.lane] ?? const <WorkflowRunActor>[]) {
      var seen = false, here = false;
      for (final n in nodesByActor[_actorKey(p.lane, actor.ordinal)] ??
          const <WorkflowRunNode>[]) {
        if (!sites.contains(n.siteId)) continue;
        seen = true;
        if (binder.has(p.phase, n.phaseName)) {
          here = true;
          break;
        }
      }
      if (here || (!seen && binder.has(p.phase, actor.phaseName)))
        claimed.add(actor);
    }
    return claimed;
  }

  StepRunStatus statusFor(
      WorkflowParticipant p, int ordinal, Set<String> sites) {
    final values = <StepRunStatus>[];
    for (final n in nodesByActor[_actorKey(p.lane, ordinal)] ??
        const <WorkflowRunNode>[]) {
      if (!sites.contains(n.siteId) || !binder.has(p.phase, n.phaseName))
        continue;
      values.add(statusOfRunNode(n));
    }
    return aggregateRunStatuses(values) ?? StepRunStatus.pending;
  }

  final participants = <WorkflowParticipant>[];
  final replacements = <String, List<String>>{};
  final participantStatuses = <String, StepRunStatus>{};
  final instances = <String, ParticipantInstance>{};
  var changed = false;
  for (final p in graph.participants) {
    final sites = sitesOf(p);
    final actors = instancesOfCard(p, sites);
    if (p.member != null) {
      final idx = p.member!.index;
      final actor = idx < actors.length ? actors[idx] : null;
      participantStatuses[p.id] = actor == null
          ? StepRunStatus.pending
          : statusFor(p, actor.ordinal, sites);
      if (actor != null) {
        instances[p.id] = ParticipantInstance(
            participant: p.id,
            ordinal: actor.ordinal,
            name: actor.name,
            bound: true);
      }
      participants.add(p);
      continue;
    }
    if (p.many != true && actors.length == 1) {
      instances[p.id] = ParticipantInstance(
          participant: p.id,
          ordinal: actors[0].ordinal,
          name: actors[0].name,
          bound: true);
      participants.add(p);
      continue;
    }
    if (p.many == true || actors.length > 1) {
      if (actors.isEmpty) {
        participants.add(p);
        continue;
      }
      changed = true;
      final ids = <String>[];
      for (final actor in actors) {
        final id = instanceCardId(p.id, actor.ordinal);
        participants.add(p.copyWith(id: id, clearMany: true));
        participantStatuses[id] = statusFor(p, actor.ordinal, sites);
        instances[id] = ParticipantInstance(
            participant: p.id, ordinal: actor.ordinal, name: actor.name);
        ids.add(id);
      }
      replacements[p.id] = ids;
      continue;
    }
    participants.add(p);
  }
  if (!changed)
    return LiveParticipantView(graph, participantStatuses, instances);
  final handoffs = <WorkflowHandoff>[];
  for (final e in graph.handoffs) {
    for (final f in replacements[e.from] ?? [e.from]) {
      for (final t in replacements[e.to] ?? [e.to]) {
        handoffs.add(WorkflowHandoff(from: f, to: t));
      }
    }
  }
  return LiveParticipantView(
      graph.copyWith(handoffs: handoffs, participants: participants),
      participantStatuses,
      instances);
}
