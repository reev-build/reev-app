// Wire -> model for the v4 `workflowRuns.runs[]` projection.
//
// The host builds that projection (`v4_workflow/delta.rs` run keys); the pane
// only reads it. Nothing here invents a value: a field the host did not send
// stays null and the widgets already draw their degraded line for it.
//
// A run without a readable `status` returns null rather than a guessed status,
// because every surface above this (digest header, stage lamps, the resumable
// control) reads status to decide what to show, and a made-up one is a lie the
// user cannot see through.
import 'workflow_artifacts.dart';
import 'workflow_graph.dart';

String? _str(Object? v) => v is String && v.isNotEmpty ? v : null;

int? _int(Object? v) => v is num ? v.toInt() : null;

RunStatus? _status(String raw) => switch (raw) {
      'pending' => RunStatus.pending,
      'running' => RunStatus.running,
      'completed' => RunStatus.completed,
      'errored' => RunStatus.errored,
      'stopped' => RunStatus.stopped,
      _ => null,
    };

/// One entry of `workflowRuns.runs`, or null when it cannot be read.
WorkflowRun? parseWorkflowRun(Object? raw) {
  if (raw is! Map) return null;
  final status = _status('${raw['status'] ?? ''}');
  if (status == null) return null;

  final nodes = <WorkflowRunNode>[];
  final rawNodes = raw['nodes'];
  if (rawNodes is List) {
    for (final n in rawNodes) {
      if (n is! Map) continue;
      final siteId = _str(n['siteId']);
      final phase = _str(n['phase']);
      if (siteId == null || phase == null) continue;
      nodes.add(WorkflowRunNode(
        siteId: siteId,
        phase: phase,
        ordinal: _int(n['ordinal']) ?? 1,
        outcome: _str(n['outcome']),
        actorSiteId: _str(n['actorSiteId']),
        actorOrdinal: _int(n['actorOrdinal']),
        phaseName: _str(n['phaseName']),
      ));
    }
  }

  final actors = <WorkflowRunActor>[];
  final rawActors = raw['actors'];
  if (rawActors is List) {
    for (final a in rawActors) {
      if (a is! Map) continue;
      final siteId = _str(a['siteId']);
      final ordinal = _int(a['ordinal']);
      if (siteId == null || ordinal == null) continue;
      actors.add(WorkflowRunActor(
        siteId: siteId,
        ordinal: ordinal,
        name: _str(a['name']),
        phaseName: _str(a['phaseName']),
        sessionId: _str(a['sessionId']),
        status: _str(a['status']),
        model: _str(a['model']),
      ));
    }
  }

  List<WorkflowRunPhaseEntry>? phases;
  final rawPhases = raw['phases'];
  if (rawPhases is List) {
    phases = <WorkflowRunPhaseEntry>[];
    for (final p in rawPhases) {
      if (p is! Map) continue;
      final name = _str(p['name']);
      if (name == null) continue;
      phases.add(
          WorkflowRunPhaseEntry(name: name, rounds: _int(p['rounds']) ?? 1));
    }
  }

  final holes = <WorkflowRunHole>[];
  final rawHoles = raw['holes'];
  if (rawHoles is List) {
    for (final h in rawHoles) {
      if (h is! Map) continue;
      final siteId = _str(h['siteId']);
      if (siteId == null) continue;
      holes.add(WorkflowRunHole(
        siteId: siteId,
        // An unreadable hole state is treated as waiting: that is the state
        // that draws something, and a filled hole drawn as waiting is visible
        // to the user rather than silently missing.
        state: '${h['state'] ?? ''}' == 'filled'
            ? RunHoleState.filled
            : RunHoleState.waiting,
        name: _str(h['name']),
        prompt: _str(h['prompt']),
        since: _int(h['since']),
        filledAt: _int(h['filledAt']),
        filledBy: _str(h['filledBy']),
      ));
    }
  }

  List<WorkflowRunUnlistedBucket>? unlisted;
  final rawUnlisted = raw['unlistedByPhase'];
  if (rawUnlisted is List) {
    unlisted = <WorkflowRunUnlistedBucket>[];
    for (final v in rawUnlisted) {
      if (v is! Map) continue;
      unlisted.add(WorkflowRunUnlistedBucket(
        phaseName: _str(v['phaseName']),
        actors: _int(v['actors']) ?? 0,
        actorsSettled: _int(v['actorsSettled']),
        actorsFailed: _int(v['actorsFailed']),
        settled: _int(v['settled']) ?? 0,
      ));
    }
  }

  final questions = <WorkflowRunPendingQuestion>[];
  final rawQuestions = raw['pendingQuestions'];
  if (rawQuestions is List) {
    for (final q in rawQuestions) {
      if (q is! Map) continue;
      questions.add(WorkflowRunPendingQuestion(
        actorSiteId: _str(q['actorSiteId']),
        actorOrdinal: _int(q['actorOrdinal']),
      ));
    }
  }

  final concurrency = raw['concurrency'];
  final usage = raw['usage'];

  return WorkflowRun(
    status: status,
    stopReason: _str(raw['stopReason']),
    nodes: nodes,
    actors: actors,
    currentPhase: _str(raw['currentPhase']),
    phases: phases,
    holes: holes,
    unlistedByPhase: unlisted,
    pendingQuestions: questions,
    subagentModel: _str(raw['subagentModel']),
    concurrencyLimit: concurrency is Map ? _int(concurrency['limit']) : null,
    concurrencyCeiling: _int(raw['concurrencyCeiling']),
    supersededBy: _str(raw['supersededBy']),
    // A state BIT from the CLI: present-and-true means resumable. Never
    // derived from status (the card chrome file says the same).
    resumable: raw['resumable'] == true,
    spentTokens: usage is Map ? (_int(usage['spentTokens']) ?? 0) : 0,
    artifactCount:
        raw['artifacts'] is List ? (raw['artifacts'] as List).length : 0,
  );
}

/// `run.artifacts[]` as the artifact strip and the digest read them. An entry
/// without an id or a known kind is dropped: a pill that cannot open anything
/// is worse than no pill.
List<WorkflowCompletionArtifact> parseWorkflowRunArtifacts(Object? raw) {
  if (raw is! List) return const [];
  final out = <WorkflowCompletionArtifact>[];
  for (final a in raw) {
    if (a is! Map) continue;
    final id = _str(a['id']);
    final kind = parseWorkflowArtifactKind('${a['kind'] ?? ''}');
    if (id == null || kind == null) continue;
    out.add(WorkflowCompletionArtifact(
      id: id,
      kind: kind,
      title: _str(a['title']),
      version: _int(a['version']),
      contentType: _str(a['contentType']),
      bytes: _int(a['bytes']),
      sourcePath: _str(a['sourcePath']),
      itemCount: _int(a['itemCount']),
      description: _str(a['description']),
      primary: a['primary'] == true,
    ));
  }
  return out;
}
