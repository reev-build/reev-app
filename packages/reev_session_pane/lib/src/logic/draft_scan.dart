// Port of workflow-timeline/draft-scan.ts: streaming draft. The model is still
// writing the script and the analyzer has not run, so the card draws the phase
// line first: stations and faint rails only, no pills, arcs or status; agents
// are only counted. A regex-level scanner, not a parser: it only knows
// `phase("...")` and `agent("...")`; a miss is harmless because the analyzer's
// model replaces the whole thing when the display arrives (invariant 10).
//
// A second `phase("implement")` with the same name is a return to that
// station (the analyzer folds it into a back edge), not a new one: the draft
// only adds, never removes. An unclosed last `phase("ver` marks the last
// station `typing`.
import 'timeline_model.dart';

class WorkflowDraftPhase {
  WorkflowDraftPhase(this.name, {this.typing = false});
  String name;
  bool typing;
}

class WorkflowDraft {
  const WorkflowDraft(this.phases, this.agents);
  final List<WorkflowDraftPhase> phases;

  /// Agent names deduped in order of appearance (counted, not drawn).
  final List<String> agents;
}

final RegExp _token = RegExp(
  r'''\b(phase|agent)\(\s*(?:(["'`])([^"'`\n]*)(\2)?)?''',
  unicode: true,
);

WorkflowDraft scanWorkflowDraft(String script) {
  final phases = <WorkflowDraftPhase>[];
  final agents = <String>[];
  for (final match in _token.allMatches(script)) {
    final kind = match.group(1);
    final quote = match.group(2);
    final body = match.group(3);
    final closing = match.group(4);
    if (quote == null) continue;
    // Template interpolation keeps only the head: `worker${i}` -> "worker".
    final name = (body ?? '').split(r'${').first.trim();
    final closed = closing != null;
    if (kind == 'phase') {
      // The station already typing is this very marker: streaming scans it many
      // times, so name it instead of opening another.
      if (phases.isNotEmpty && phases.last.typing) {
        phases.last.name = name;
        if (closed) phases.last.typing = false;
        continue;
      }
      if (closed && phases.any((p) => p.name == name)) continue;
      phases.add(WorkflowDraftPhase(name, typing: !closed));
      continue;
    }
    if (!closed || name.isEmpty) continue;
    if (!agents.contains(name)) agents.add(name);
  }
  return WorkflowDraft(phases, agents);
}

/// Draft to timeline model: stations and faint rails only.
WorkflowTimelineModel draftTimeline(WorkflowDraft draft) {
  final stations = [
    for (var i = 0; i < draft.phases.length; i++)
      TimelineStation(
        id: 'draft:$i',
        naming: PhaseNaming(id: 'draft:$i', name: draft.phases[i].name),
        onLoop: false,
        pills: const [],
        rounds: 0,
        status: null,
        track: 0,
        visited: false,
        typing: draft.phases[i].typing,
      ),
  ];
  return WorkflowTimelineModel(
    arcs: const [],
    bands: const [],
    draft: (agents: draft.agents.length),
    live: false,
    rails: [
      for (var i = 0; i + 1 < stations.length; i++)
        TimelineRail(from: i, to: i + 1, ink: TimelineInk.faint),
    ],
    runningIndex: null,
    stations: stations,
  );
}
