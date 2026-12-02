import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/stage_lamps.dart';
import 'package:reev_session_pane/src/logic/station_observation.dart';
import 'package:reev_session_pane/src/logic/timeline_bands.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';

WorkflowStep step(String id, String phase, {String lane = 'a1', String? fill, String kind = 'ask'}) =>
    WorkflowStep(id: id, kind: kind, lane: lane, phase: phase, fill: fill);

WorkflowParticipant part(String id, String phase, List<String> steps, {String lane = 'a1'}) =>
    WorkflowParticipant(id: id, lane: lane, phase: phase, steps: steps);

WorkflowGraph linear({List<WorkflowPhaseEdge>? edges}) => WorkflowGraph(
      steps: [step('s1', 'p1'), step('s2', 'p2'), step('s3', 'p3')],
      lanes: const [WorkflowLane(id: 'a1', name: 'writer')],
      participants: [
        part('pa1', 'p1', ['s1']),
        part('pa2', 'p2', ['s2']),
        part('pa3', 'p3', ['s3']),
      ],
      phases: const [
        WorkflowPhase(id: 'p1', name: 'plan'),
        WorkflowPhase(id: 'p2', name: 'build'),
        WorkflowPhase(id: 'p3', name: 'ship'),
      ],
      phaseEdges: edges ??
          const [
            WorkflowPhaseEdge(from: 'p1', to: 'p2'),
            WorkflowPhaseEdge(from: 'p2', to: 'p3'),
          ],
    );

void main() {
  group('static model', () {
    test('three stations, two rails, no arcs, no run', () {
      final m = buildWorkflowTimeline(linear(), null);
      expect(m.stations.map((s) => s.id), ['p1', 'p2', 'p3']);
      expect(m.rails.length, 2);
      expect(m.arcs, isEmpty);
      expect(m.live, false);
      expect(m.runningIndex, isNull);
      expect(m.stations.every((s) => s.status == null), true);
      expect(m.rails.every((r) => r.ink == TimelineInk.faint), true);
      expect(m.stations[0].pills.single.status, isNull);
      expect(m.stations[0].pills.single.slot, isNull);
    });

    test('shared cache returns the same object per (graph, run)', () {
      final g = linear();
      expect(identical(buildWorkflowTimeline(g, null), buildWorkflowTimeline(g, null)), true);
      expect(identical(buildWorkflowTimeline(g, null), buildWorkflowTimeline(linear(), null)), false);
      const run = WorkflowRun(status: RunStatus.running);
      expect(identical(buildWorkflowTimeline(g, run), buildWorkflowTimeline(g, null)), false);
    });

    test('no phases: implicit single station', () {
      final m = buildWorkflowTimeline(
        WorkflowGraph(
          steps: [step('s1', 'unphased')],
          lanes: const [WorkflowLane(id: 'a1')],
          participants: [part('pa1', 'unphased', ['s1'])],
        ),
        null,
      );
      expect(m.stations.single.id, implicitPhaseId);
      expect(m.rails, isEmpty);
    });
  });

  group('live model', () {
    test('running station, marching inbound rail, strong visited rail', () {
      final run = WorkflowRun(
        status: RunStatus.running,
        currentPhase: 'build',
        phases: const [
          WorkflowRunPhaseEntry(name: 'plan'),
          WorkflowRunPhaseEntry(name: 'build'),
        ],
        nodes: const [
          WorkflowRunNode(siteId: 's1', phase: 'settled', outcome: 'done', actorSiteId: 'a1', actorOrdinal: 1),
          WorkflowRunNode(siteId: 's2', phase: 'executing', actorSiteId: 'a1', actorOrdinal: 1),
        ],
        actors: const [WorkflowRunActor(siteId: 'a1', ordinal: 1, name: 'ada', sessionId: 'sess')],
      );
      final m = buildWorkflowTimeline(linear(), run);
      expect(m.live, true);
      expect(m.runningIndex, 1);
      expect(m.stations[0].status, StepRunStatus.done);
      expect(m.stations[1].status, StepRunStatus.running);
      expect(m.stations[2].status, StepRunStatus.pending);
      expect(m.rails[0].ink, TimelineInk.march);
      expect(m.rails[1].ink, TimelineInk.faint);
      expect(m.stations[0].fraction, (settled: 1, observed: 1));
      final pill = m.stations[1].pills.single;
      expect(pill.runtimeName, 'ada');
      expect(pill.instance!.sessionId, 'sess');
      expect(pill.slot!.ordinal, 1);
      expect(pill.avatarIndex, 0);
    });

    test('back edge makes an arc, loop flag and marching re-entry', () {
      final g = linear(edges: const [
        WorkflowPhaseEdge(from: 'p1', to: 'p2'),
        WorkflowPhaseEdge(from: 'p2', to: 'p3'),
        WorkflowPhaseEdge(from: 'p3', to: 'p1', back: true),
      ]);
      final run = WorkflowRun(
        status: RunStatus.running,
        currentPhase: 'plan',
        phases: const [
          WorkflowRunPhaseEntry(name: 'plan', rounds: 2),
          WorkflowRunPhaseEntry(name: 'build'),
          WorkflowRunPhaseEntry(name: 'ship'),
        ],
        nodes: const [
          WorkflowRunNode(siteId: 's3', phase: 'settled', outcome: 'done', ordinal: 1),
        ],
      );
      final m = buildWorkflowTimeline(g, run);
      expect(m.arcs.length, 1);
      expect(m.arcs.single.to < m.arcs.single.from, true);
      expect(m.stations.map((s) => s.onLoop), [true, false, true]);
      expect(m.stations[0].rounds, 2);
      expect(m.arcs.single.ink, TimelineInk.march);
    });

    test('pending question flags asking pill', () {
      final run = WorkflowRun(
        status: RunStatus.running,
        nodes: const [WorkflowRunNode(siteId: 's1', phase: 'executing', actorSiteId: 'a1', actorOrdinal: 1)],
        actors: const [WorkflowRunActor(siteId: 'a1', ordinal: 1)],
        pendingQuestions: const [WorkflowRunPendingQuestion(actorSiteId: 'a1', actorOrdinal: 1)],
      );
      final m = buildWorkflowTimeline(linear(), run);
      expect(m.stations[0].pills.single.asking, true);
    });
  });

  group('stage lamps', () {
    test('stationStatus sequential rules', () {
      const running = WorkflowRun(status: RunStatus.running);
      const done = WorkflowRun(status: RunStatus.completed);
      const stopped = WorkflowRun(status: RunStatus.stopped);
      expect(stationStatus(null, null, true, true), isNull);
      expect(stationStatus(running, StepRunStatus.failed, false, false), StepRunStatus.failed);
      expect(stationStatus(running, null, true, false), StepRunStatus.running);
      expect(stationStatus(done, null, true, true), StepRunStatus.done);
      expect(stationStatus(stopped, null, true, true), StepRunStatus.failed);
      expect(stationStatus(running, StepRunStatus.done, false, false), StepRunStatus.done);
      expect(stationStatus(running, null, false, true), StepRunStatus.done);
      expect(stationStatus(running, null, false, false), StepRunStatus.pending);
    });

    test('stage with no nodes is pending while live; feeder keeps done running', () {
      const run = WorkflowRun(status: RunStatus.running);
      final out = stageStatuses(
        run: run,
        nodeStatuses: const [StepRunStatus.done, StepRunStatus.done],
        entered: const [true, true],
        hasMembers: const [true, true],
        alongside: const [[], []],
        streams: const [StreamSpec(0, 1)],
        sequential: const [StepRunStatus.done, StepRunStatus.done],
      );
      // station 0 is a stage with status done; it is not open (done), station 1 has no open feeder.
      expect(out, [StepRunStatus.done, StepRunStatus.done]);
      final open = stageStatuses(
        run: run,
        nodeStatuses: const [StepRunStatus.running, StepRunStatus.done],
        entered: const [true, true],
        hasMembers: const [true, true],
        alongside: const [[], []],
        streams: const [StreamSpec(0, 1)],
        sequential: const [StepRunStatus.running, StepRunStatus.done],
      );
      expect(open, [StepRunStatus.running, StepRunStatus.running]);
      final none = stageStatuses(
        run: run,
        nodeStatuses: const [null, null],
        entered: const [true, true],
        hasMembers: const [true, true],
        alongside: const [[1], [0]],
        streams: const [],
        sequential: const [StepRunStatus.done, StepRunStatus.done],
      );
      expect(none, [StepRunStatus.pending, StepRunStatus.pending]);
    });

    test('phaseStreamIndexes dedupes and drops self loops', () {
      final out = phaseStreamIndexes(
        const [
          WorkflowPhaseStream(from: 'a', to: 'b'),
          WorkflowPhaseStream(from: 'a', to: 'b'),
          WorkflowPhaseStream(from: 'a', to: 'a'),
          WorkflowPhaseStream(from: 'a', to: 'zz'),
        ],
        {'a': 0, 'b': 1},
      );
      expect(out.length, 1);
      expect(out.single.from, 0);
    });

    test('streamInk', () {
      expect(streamInk(fromStatus: StepRunStatus.running, toStatus: StepRunStatus.running, toHasFraction: false), TimelineInk.march);
      expect(streamInk(fromStatus: null, toStatus: null, toHasFraction: true), TimelineInk.strong);
      expect(streamInk(fromStatus: null, toStatus: null, toHasFraction: false), TimelineInk.faint);
    });
  });

  group('station observation', () {
    test('phaseEntryFor prefers exact, falls back to 128 prefix', () {
      final long = 'x' * 128;
      final run = WorkflowRun(status: RunStatus.running, phases: [
        WorkflowRunPhaseEntry(name: '${long}tail', rounds: 3),
        const WorkflowRunPhaseEntry(name: 'plan'),
      ]);
      expect(phaseEntryFor(run, 'plan')!.name, 'plan');
      expect(phaseEntryFor(run, long)!.rounds, 3);
      expect(phaseEntryFor(run, null), isNull);
      expect(phaseEntryFor(null, 'plan'), isNull);
    });

    test('unlisted nodes lift fraction numerator and denominator', () {
      const run = WorkflowRun(
        status: RunStatus.running,
        unlistedByPhase: [WorkflowRunUnlistedBucket(actors: 2, actorsSettled: 1, settled: 5)],
      );
      final g = linear();
      final u = stationUnlisted(run, phaseBinder(g, run), 'p1')!;
      expect((u.actors, u.settled, u.failed, u.nodesSettled), (2, 1, 0, 5));
      final o = observePhase(run, {'s1'}, null, (_) => true, u);
      expect((o.observed, o.settled, o.visited, o.entered), (5, 5, false, false));
      expect(stationUnlisted(const WorkflowRun(status: RunStatus.running), phaseBinder(g, null), 'p1'), isNull);
    });
  });

  group('holes', () {
    const h1 = 'hole#0123abcd';
    const h2 = 'hole#deadbeef';

    test('id pattern', () {
      expect(isHoleSiteId(h1), true);
      expect(isHoleSiteId('hole#xyz'), false);
      expect(isHoleSiteId('p1'), false);
    });

    WorkflowGraph withOpenHole({bool tail = true}) => WorkflowGraph(
          steps: [step('s1', 'p1'), step(h1, h1, lane: 'main', kind: 'hole')],
          lanes: const [WorkflowLane(id: 'a1')],
          participants: [part('pa1', 'p1', ['s1'])],
          phases: const [WorkflowPhase(id: 'p1', name: 'plan'), WorkflowPhase(id: h1, name: 'later')],
          phaseEdges: const [WorkflowPhaseEdge(from: 'p1', to: h1)],
          holes: [WorkflowDisplayHole(siteId: h1, tail: tail)],
        );

    test('open tail hole: dashed rail, open stub', () {
      final m = buildWorkflowTimeline(withOpenHole(), null);
      expect(m.stations[1].hole!.state, TimelineHoleState.open);
      expect(m.rails.single.dashed, true);
      expect(m.tailStub, TimelineTailStub.open);
    });

    test('waiting hole is the running station', () {
      const run = WorkflowRun(status: RunStatus.running, holes: [
        WorkflowRunHole(siteId: h1, state: RunHoleState.waiting, prompt: 'go', since: 7),
      ]);
      final m = buildWorkflowTimeline(withOpenHole(), run);
      expect(m.stations[1].hole!.state, TimelineHoleState.waiting);
      expect(m.stations[1].hole!.prompt, 'go');
      expect(m.stations[1].status, StepRunStatus.running);
      expect(m.stations[1].visited, true);
      expect(m.runningIndex, 1);
    });

    WorkflowGraph filledGraph() => WorkflowGraph(
          steps: [step('s1', 'p1'), step('s2', 'f1', fill: h1), step('s3', 'f2', fill: h1)],
          lanes: const [WorkflowLane(id: 'a1')],
          participants: [part('pa1', 'p1', ['s1']), part('pa2', 'f1', ['s2']), part('pa3', 'f2', ['s3'])],
          phases: const [
            WorkflowPhase(id: 'p1', name: 'plan'),
            WorkflowPhase(id: h1, name: 'later'),
            WorkflowPhase(id: 'f1', name: 'one', fill: h1),
            WorkflowPhase(id: 'f2', name: 'two', fill: h1),
          ],
          phaseEdges: const [
            WorkflowPhaseEdge(from: 'p1', to: h1),
            WorkflowPhaseEdge(from: h1, to: 'f1'),
            WorkflowPhaseEdge(from: 'f1', to: 'f2'),
          ],
        );

    test('filled hole with body: headed phase contracted, head covers body, edges stitched', () {
      final m = buildWorkflowTimeline(filledGraph(), null, {h1: 'Fill name'});
      expect(m.stations.map((s) => s.id), ['p1', 'f1', 'f2']);
      expect(m.fills.length, 1);
      expect(m.fills.single.name, 'Fill name');
      expect((m.fills.single.from, m.fills.single.to), (1, 2));
      expect(m.stations[1].fill, h1);
      expect(m.rails.length, 2);
      expect(m.rails.every((r) => r.dashed == false), true);
    });

    test('nested fills: outer covers inner, outer first', () {
      final g = WorkflowGraph(
        steps: [step(h2, 'g1', kind: 'hole', lane: 'main', fill: h1), step('s2', 'f1', fill: h1)],
        phases: const [
          WorkflowPhase(id: h1, name: 'outer'),
          WorkflowPhase(id: 'f1', name: 'a', fill: h1),
          WorkflowPhase(id: h2, name: 'inner', fill: h1),
          WorkflowPhase(id: 'g1', name: 'b', fill: h2),
        ],
        phaseEdges: const [],
      );
      final t = holeTable(g, g.phases!, null, null);
      expect(t.parents[h2], h1);
      expect(t.fills.map((f) => f.holeId), [h1, h2].where(t.fills.map((f) => f.holeId).contains));
      final outer = t.fills.firstWhere((f) => f.holeId == h1);
      expect(outer.to, 3);
      expect(fillContains(h1, h2, t.parents), true);
      expect(fillContains(h2, h1, t.parents), false);
    });

    test('holeAncestors survives a cycle', () {
      expect(holeAncestors(h1, {h1: h2, h2: h1}), [h1, h2]);
    });

    test('narrowTimelineToFill keeps fill stations plus ghost neighbours', () {
      final m = buildWorkflowTimeline(filledGraph(), null, {h1: 'x'});
      final n = narrowTimelineToFill(m, h1)!;
      expect(n.stations.length, 3);
      expect(n.stations.map((s) => s.ghost), [true, false, false]);
      expect(n.rails.length, 2);
      expect(n.fills.single.from, 1);
      expect(n.arcs, isEmpty);
      expect(narrowTimelineToFill(m, 'hole#00000000'), isNull);
    });
  });
}
