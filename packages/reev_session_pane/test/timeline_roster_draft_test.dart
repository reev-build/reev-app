import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/draft_scan.dart';
import 'package:reev_session_pane/src/logic/roster_model.dart';
import 'package:reev_session_pane/src/logic/station_observation.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/timeline_pill_activity.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';

TimelinePill pill(String key, StepRunStatus? status,
        {bool asking = false, List<String> steps = const []}) =>
    TimelinePill(
      key: key,
      lane: LaneRef(id: key, laneClass: LaneClass.agent),
      laneClass: LaneClass.agent,
      status: status,
      stepIds: steps,
      asking: asking,
    );

void main() {
  group('roster', () {
    final pills = [
      for (var i = 0; i < 8; i++) pill('p$i', StepRunStatus.done),
    ];

    test('at or under the threshold there is no roster; unlisted count toward it', () {
      expect(stationRoster(pills.take(6).toList(), pins: 5), isNull);
      expect(stationRoster(pills.take(4).toList(), pins: 5,
          unlisted: const RosterUnlisted(actors: 3)), isNotNull);
      expect(stationRoster(pills.take(4).toList(), pins: 5,
          unlisted: const RosterUnlisted(actors: 2)), isNull);
    });

    test('pin order asking, running, failed, then participant order', () {
      final ps = [
        pill('a', StepRunStatus.done),
        pill('b', StepRunStatus.failed),
        pill('c', StepRunStatus.running),
        pill('d', StepRunStatus.done, asking: true),
        pill('e', StepRunStatus.done),
        pill('f', StepRunStatus.done),
        pill('g', StepRunStatus.pending),
      ];
      final r = stationRoster(ps, pins: 4)!;
      expect(r.pinned.map((p) => p.key), ['d', 'c', 'b', 'a']);
      expect(r.rest.map((p) => p.key), ['e', 'f', 'g']);
      expect(r.total, 7);
    });

    test('running pills are not capped by the other buckets but by pins', () {
      final ps = [for (var i = 0; i < 9; i++) pill('r$i', StepRunStatus.running)];
      final r = stationRoster(ps, pins: 5)!;
      expect(r.pinned.length, 5);
      expect(r.pinned.map((p) => p.key), ['r0', 'r1', 'r2', 'r3', 'r4']);
    });

    test('counts include unlisted: settled-failed done, failed, rest pending; static counts pending', () {
      final ps = [for (var i = 0; i < 7; i++) pill('s$i', null)];
      final r = stationRoster(ps,
          pins: 5, unlisted: const RosterUnlisted(actors: 10, settled: 6, failed: 2))!;
      expect(r.counts[StepRunStatus.pending], 7 + 4);
      expect(r.counts[StepRunStatus.done], 4);
      expect(r.counts[StepRunStatus.failed], 2);
      expect(r.total, 17);
      final rest = rosterRestCounts(r);
      expect(rest[StepRunStatus.pending], 2 + 4);
      expect(rest[StepRunStatus.done], 4);
      expect(rest[StepRunStatus.failed], 2);
    });

    test('rosterMore deck by attention order; failed excludes pinned, includes unlisted', () {
      final ps = [
        for (var i = 0; i < 5; i++) pill('run$i', StepRunStatus.running),
        pill('d1', StepRunStatus.done),
        pill('f1', StepRunStatus.failed),
        pill('p1', StepRunStatus.pending),
        pill('d2', StepRunStatus.done),
      ];
      final r = stationRoster(ps, pins: 5, unlisted: const RosterUnlisted(actors: 2, settled: 2, failed: 1))!;
      final m = rosterMore(r);
      expect(m.count, 4 + 2);
      expect(m.deck.map((p) => p.key), ['f1', 'p1', 'd1']);
      expect(m.failed, 2);
      expect(rosterMore(r, 1).deck.length, 1);
    });

    test('rosterRoll groups by attention order and skips empty groups', () {
      final ps = [
        for (var i = 0; i < 5; i++) pill('run$i', StepRunStatus.running),
        pill('d1', StepRunStatus.done),
        pill('f1', StepRunStatus.failed),
        pill('d2', StepRunStatus.done),
      ];
      final r = stationRoster(ps, pins: 5)!;
      final roll = rosterRoll(r);
      expect(roll.map((g) => g.status), [StepRunStatus.failed, StepRunStatus.done]);
      expect(roll.last.pills.map((p) => p.key), ['d1', 'd2']);
    });

    test('stationRosterOf reads the unlisted slot but not nodesSettled', () {
      final st = TimelineStation(
        id: 'x',
        naming: const PhaseNaming(id: 'x'),
        pills: [for (var i = 0; i < 3; i++) pill('q$i', null)],
        status: null,
        visited: false,
        rounds: 0,
        onLoop: false,
        track: 0,
        unlisted: const StationUnlisted(actors: 5, settled: 1, failed: 0, nodesSettled: 99),
      );
      final r = stationRosterOf(st, rosterPinsCard)!;
      expect(r.total, 8);
      expect(r.unlisted.actors, 5);
    });

    test('pillInstanceKey', () {
      expect(pillInstanceKey(pill('x', null)), isNull);
      expect(
        pillInstanceKey(const TimelinePill(
          key: 'k',
          lane: LaneRef(id: 'a', laneClass: LaneClass.agent),
          laneClass: LaneClass.agent,
          status: null,
          stepIds: [],
          instance: TimelinePillInstance(siteId: 'a1', ordinal: 3),
        )),
        'a1@3',
      );
    });
  });

  group('pill activity', () {
    const graph = WorkflowGraph(steps: [
      WorkflowStep(id: 'h', kind: 'hole', lane: 'main', label: 'hole label'),
      WorkflowStep(id: 's1', kind: 'ask', lane: 'a1', label: 'first'),
      WorkflowStep(id: 's2', kind: 'ask', lane: 'a1', label: 'second'),
      WorkflowStep(id: 's3', kind: 'world-read', lane: 'a1', label: 'third'),
    ]);

    test('counts asks and reads, skips holes; label falls back first', () {
      final a = pillActivity(graph, null, pill('x', null, steps: ['h', 's1', 's2', 's3', 'nope']));
      expect((a.asks, a.reads, a.label), (2, 1, 'first'));
      expect(pillActivity(graph, null, pill('x', null)).label, '');
    });

    test('running label wins, else last settled', () {
      const run = WorkflowRun(status: RunStatus.running, nodes: [
        WorkflowRunNode(siteId: 's1', phase: 'settled', outcome: 'done'),
        WorkflowRunNode(siteId: 's2', phase: 'settled', outcome: 'done'),
        WorkflowRunNode(siteId: 's3', phase: 'executing'),
      ]);
      final p = pill('x', null, steps: ['s1', 's2', 's3']);
      expect(pillActivity(graph, run, p).label, 'third');
      const run2 = WorkflowRun(status: RunStatus.running, nodes: [
        WorkflowRunNode(siteId: 's1', phase: 'settled', outcome: 'done'),
        WorkflowRunNode(siteId: 's2', phase: 'settled', outcome: 'failed'),
      ]);
      expect(pillActivity(graph, run2, pill('x', null, steps: ['s1', 's2'])).label, 'second');
    });
  });

  group('draft scan', () {
    test('phases and agents, closed and typing', () {
      final d = scanWorkflowDraft('''
        phase("plan");
        const a = agent("writer");
        agent("writer");
        phase('build');
        phase("ver''');
      expect(d.phases.map((p) => p.name), ['plan', 'build', 'ver']);
      expect(d.phases.map((p) => p.typing), [false, false, true]);
      expect(d.agents, ['writer']);
    });

    test('repeated closed phase is a return, not a new station', () {
      final d = scanWorkflowDraft('phase("a") phase("b") phase("a")');
      expect(d.phases.map((p) => p.name), ['a', 'b']);
    });

    test('typing station is named in place as the stream grows', () {
      expect(scanWorkflowDraft('phase("pl').phases.single.typing, true);
      final d = scanWorkflowDraft('phase("plan")');
      expect(d.phases.single.name, 'plan');
      expect(d.phases.single.typing, false);
    });

    test('template interpolation keeps the head; unclosed or empty agents ignored', () {
      final d = scanWorkflowDraft('agent(`worker\${i}`) agent("") agent("half');
      expect(d.agents, ['worker']);
    });

    test('bare phase( with no quote is ignored', () {
      expect(scanWorkflowDraft('phase(name)').phases, isEmpty);
    });

    test('draftTimeline: stations, faint rails, no pills, agents counted', () {
      final m = draftTimeline(scanWorkflowDraft('phase("a") phase("b") phase("c") agent("x") agent("y")'));
      expect(m.stations.map((s) => s.id), ['draft:0', 'draft:1', 'draft:2']);
      expect(m.stations.last.naming.name, 'c');
      expect(m.stations.every((s) => s.pills.isEmpty && s.status == null), true);
      expect(m.rails.map((r) => (r.from, r.to)), [(0, 1), (1, 2)]);
      expect(m.rails.every((r) => r.ink == TimelineInk.faint), true);
      expect(m.draft!.agents, 2);
      expect(m.live, false);
      expect(m.arcs, isEmpty);
    });
  });
}
