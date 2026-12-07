// Port of workflow-timeline/timeline-summary.ts: copy material for card header
// details and footer summary lines. The side header's summary line reads here
// too: one run must say the same sentence on both surfaces.
//
// Pure functions + an injected formatMessage. The intl has no ICU plurals in the
// reference, so singular and plural are separate keys (kept for parity).
import 'subagent_model_label.dart';
import 'timeline_model.dart';
import 'workflow_graph.dart';

class TimelineCounts {
  const TimelineCounts(
      {required this.phases, required this.agents, required this.steps});
  final int phases;

  /// Distinct subagent lanes (synthetic lanes excluded).
  final int agents;
  final int steps;
}

TimelineCounts timelineCounts(
    WorkflowTimelineModel model, WorkflowGraph? graph) {
  final lanes = <String>{};
  for (final station in model.stations) {
    for (final pill in station.pills) {
      if (pill.laneClass == LaneClass.agent) lanes.add(pill.lane.id);
    }
  }
  // Drafts draw no pills; the scanner gives the agent count directly.
  final agents = model.draft?.agents ?? lanes.length;
  return TimelineCounts(
      agents: agents,
      phases: model.stations.length,
      steps: graph?.steps.length ?? 0);
}

/// Most rounds a station on a loop has reached; 0 with no loop or not reached.
int timelineRounds(WorkflowTimelineModel model) {
  var rounds = 0;
  for (final station in model.stations) {
    if (station.onLoop && station.rounds > rounds) rounds = station.rounds;
  }
  return rounds;
}

/// toLocaleString parity for integers with Western digits: thousands commas.
String groupDigits(int value) {
  final neg = value < 0;
  final s = value.abs().toString();
  final b = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) b.write(',');
    b.write(s[i]);
  }
  return neg ? '-$b' : b.toString();
}

String _count(FormatMessage format, String one, String many, int value) =>
    format(value == 1 ? one : many, {'count': groupDigits(value)});

bool _active(WorkflowRun run) =>
    run.status == RunStatus.pending || run.status == RunStatus.running;

int _working(WorkflowRun run) =>
    run.actors.where((a) => a.status == 'running').length;

/// Confirm-window header right side says only the phase count: agents and steps
/// are visible on the timeline below.
String workflowPhasesDetail(
  FormatMessage format,
  WorkflowTimelineModel model,
  WorkflowGraph? graph,
) {
  final counts = timelineCounts(model, graph);
  // Open holes are not phases: "2 phases . 2 holes".
  final holes = model.stations
      .where((s) => s.hole != null && s.hole!.state.name != 'filled')
      .length;
  final phases = _count(format, 'chat.toolCall.workflow.card.phase',
      'chat.toolCall.workflow.card.phases', counts.phases - holes);
  return holes == 0
      ? phases
      : '$phases \u00b7 ${_count(format, 'chat.toolCall.workflow.card.hole', 'chat.toolCall.workflow.card.holes', holes)}';
}

/// Subagent segment: running counts the working ones, finished counts the total
/// (projection vs static graph, the larger).
String _agentsPart(
    FormatMessage format, WorkflowTimelineModel model, WorkflowRun? run) {
  if (run != null && _active(run)) {
    return _count(format, 'chat.toolCall.workflow.card.agentWorking',
        'chat.toolCall.workflow.card.agentsWorking', _working(run));
  }
  final agents = [run?.actors.length ?? 0, timelineCounts(model, null).agents]
      .reduce((a, b) => a > b ? a : b);
  return _count(format, 'chat.toolCall.workflow.card.agent',
      'chat.toolCall.workflow.card.agents', agents);
}

/// Card header detail: phase and subagent counts ONLY (no steps on the card).
/// Authoring / pending count the static graph; once linked to a run the phase
/// count stays and subagents become "n working" or the total. The optional
/// resolved subagent model name rides last in the same muted text.
String workflowHeaderDetail(
  FormatMessage format,
  WorkflowTimelineModel model,
  WorkflowGraph? graph,
  WorkflowRun? run, [
  String? subagentModelName,
]) {
  final parts = [
    workflowPhasesDetail(format, model, graph),
    _agentsPart(format, model, run)
  ];
  if (subagentModelName != null) parts.add(subagentModelName);
  return parts.join(' \u00b7 ');
}

/// Header detail string plus its tooltip in one go: both cards must say the
/// same sentence. Absent when no timeline model could be built.
({String detail, String? title})? workflowCardDetail(
  FormatMessage format,
  WorkflowTimelineModel? model,
  WorkflowGraph? graph,
  WorkflowRun? run, {
  String? Function(String providerId)? providerName,
  WorkflowSubagentModelDeps? deps,
}) {
  if (model == null) return null;
  final subagentModel = workflowSubagentModelCardLabel(
    run?.subagentModel,
    deps ??
        WorkflowSubagentModelDeps(
            formatMessage: format, providerName: providerName),
  );
  return (
    detail:
        workflowHeaderDetail(format, model, graph, run, subagentModel?.name),
    title: subagentModel?.title,
  );
}

/// INFERRED: workflowRunStepCounts from @zcode/shared. Settled/total across the
/// table AND out of table (instances that hit the bound and never entered the
/// table still count as steps): `unlistedByPhase[].settled` adds to both.
({int settled, int total}) workflowRunStepCounts(WorkflowRun run) {
  var settled = run.nodes.where((n) => n.phase == 'settled').length;
  var total = run.nodes.length;
  for (final b in run.unlistedByPhase ?? const <WorkflowRunUnlistedBucket>[]) {
    settled += b.settled;
    total += b.settled;
  }
  return (settled: settled, total: total);
}

/// Run detail summary segments: `1 agent working . 4/7 steps . 42,118 tokens .
/// round 2`; terminal: `3 agents . 11/11 steps . ... . 3 rounds . 2 artifacts`.
/// Plain strings; the separator is drawn by the renderer. The last segment
/// counts ARTIFACTS the script delivered via `artifact.*`, not `report` entries.
List<String> workflowSummaryParts(
  FormatMessage format,
  WorkflowTimelineModel model,
  WorkflowRun run, {
  bool tokens = true,
  String? subagentModelName,
}) {
  final parts = <String>[];
  if (subagentModelName != null) {
    parts.add(format('chat.toolCall.workflow.run.subagentModel.label',
        {'model': subagentModelName}));
  }
  final active = _active(run);
  if (active) {
    parts.add(_count(format, 'chat.toolCall.workflow.card.agentWorking',
        'chat.toolCall.workflow.card.agentsWorking', _working(run)));
  } else {
    final agents = [run.actors.length, timelineCounts(model, null).agents]
        .reduce((a, b) => a > b ? a : b);
    parts.add(_count(format, 'chat.toolCall.workflow.card.agent',
        'chat.toolCall.workflow.card.agents', agents));
  }
  final steps = workflowRunStepCounts(run);
  parts.add(format('chat.toolCall.workflow.card.steps',
      {'done': steps.settled, 'total': steps.total}));
  if (tokens) {
    parts.add(format('chat.toolCall.workflow.card.tokens',
        {'count': groupDigits(run.spentTokens)}));
  }
  final rounds = timelineRounds(model);
  if (rounds >= 2) {
    parts.add(active
        ? format('chat.toolCall.workflow.card.round', {'count': rounds})
        : format('chat.toolCall.workflow.card.rounds', {'count': rounds}));
  }
  if (run.artifactCount > 0) {
    parts.add(_count(format, 'chat.toolCall.workflow.card.artifact',
        'chat.toolCall.workflow.card.artifacts', run.artifactCount));
  }
  return parts;
}
