import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';

void main() {
  const graph = WorkflowGraph(
    steps: [
      WorkflowStep(id: 's1', kind: 'ask', lane: 'a1', phase: 'p1'),
      WorkflowStep(id: 's2', kind: 'world-read', lane: 'workspace', phase: 'p1'),
    ],
    lanes: [WorkflowLane(id: 'a1'), WorkflowLane(id: 'a2')],
    participants: [
      WorkflowParticipant(id: 'c1', lane: 'a1', phase: 'p1', steps: ['s1'], many: true),
      WorkflowParticipant(id: 'c2', lane: 'workspace', phase: 'p1', steps: ['s2']),
    ],
    handoffs: [WorkflowHandoff(from: 'c1', to: 'c2')],
    phases: [WorkflowPhase(id: 'p1', name: 'plan')],
  );

  test('status folding', () {
    expect(aggregateRunStatuses([]), isNull);
    expect(aggregateRunStatuses([StepRunStatus.failed, StepRunStatus.running]),
        StepRunStatus.running);
    expect(aggregateRunStatuses([StepRunStatus.done, StepRunStatus.pending]),
        StepRunStatus.running);
    expect(aggregateRunStatuses([StepRunStatus.done, StepRunStatus.failed]),
        StepRunStatus.failed);
    expect(statusOfRunNode(const WorkflowRunNode(siteId: 's1', phase: 'settled', outcome: 'cancelled')),
        StepRunStatus.failed);
    expect(statusOfRunNode(const WorkflowRunNode(siteId: 's1', phase: 'waiting')),
        StepRunStatus.pending);
  });

  test('phase name prefix only at the bound', () {
    expect(phaseNameMatches('plan', 'plan fix'), isFalse);
    final long = 'x' * 128;
    expect(phaseNameMatches(long, '${long}yz'), isTrue);
    expect(phaseNameMatches(null, 'a'), isFalse);
  });

  test('overlay is a partial table; absent != pending', () {
    const run = WorkflowRun(status: RunStatus.running, nodes: [
      WorkflowRunNode(
          siteId: 's1', phase: 'executing', actorSiteId: 'a1', actorOrdinal: 1),
    ], actors: [
      WorkflowRunActor(siteId: 'a1', ordinal: 1),
    ]);
    final o = workflowRunOverlay(run, graph);
    expect(o.statuses['s1'], StepRunStatus.running);
    expect(o.statuses.containsKey('s2'), isFalse);
    expect(o.animatedEdges, isTrue);
    expect(workflowRunOverlay(null, graph).statuses, isEmpty);
  });

  test('live view splits a many card per actor and copies handoffs', () {
    const run = WorkflowRun(status: RunStatus.running, nodes: [
      WorkflowRunNode(siteId: 's1', phase: 'executing', actorSiteId: 'a1', actorOrdinal: 1),
      WorkflowRunNode(siteId: 's1', phase: 'settled', outcome: 'done', actorSiteId: 'a1', actorOrdinal: 2),
    ], actors: [
      WorkflowRunActor(siteId: 'a1', ordinal: 2, name: 'b'),
      WorkflowRunActor(siteId: 'a1', ordinal: 1, name: 'a'),
    ]);
    final v = liveParticipantView(graph, run);
    expect(v.graph.participants.map((p) => p.id), ['c1@1', 'c1@2', 'c2']);
    expect(v.graph.handoffs.length, 2);
    expect(v.participantStatuses['c1@1'], StepRunStatus.running);
    expect(v.participantStatuses['c1@2'], StepRunStatus.done);
    expect(liveParticipantView(graph, null).graph, same(graph));
  });

  test('implicit phase, lane naming, stop reasons', () {
    const bare = WorkflowGraph(
      steps: [WorkflowStep(id: 's', kind: 'ask', lane: 'a1')],
      participants: [WorkflowParticipant(id: 'c', lane: 'a1', phase: 'unphased', steps: ['s'])],
      sink: ['out'],
    );
    final g = withImplicitPhase(bare);
    expect(g.phases!.single.id, implicitPhaseId);
    expect(g.exits, [implicitPhaseId]);
    expect(withImplicitPhase(graph), same(graph));

    String fmt(String id, {Map<String, Object>? values}) =>
        values == null ? id : '$id:${values['index']}';
    final refs = laneRefsById(const [
      WorkflowLane(id: 'a1'), WorkflowLane(id: 'a2'), WorkflowLane(id: 'main'),
      WorkflowLane(id: 'a3', name: 'named'),
    ]);
    expect(laneDisplayName(refs['a2']!, fmt), 'chat.toolCall.workflow.graph.lane.anonymousIndexed:2');
    expect(laneDisplayName(refs['a3']!, fmt), 'named');
    expect(laneDisplayName(refs['main']!, fmt), 'chat.toolCall.workflow.graph.lane.anonymous');
    expect(refs['a1']!.anonymousIndex, 1);

    expect(readWorkflowRunStopReason(const WorkflowRun(status: RunStatus.stopped, stopReason: 'superseded')), 'superseded');
    expect(readWorkflowRunStopReason(const WorkflowRun(status: RunStatus.running, stopReason: 'user')), isNull);
  });
}
