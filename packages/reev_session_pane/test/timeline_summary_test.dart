import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/model_picker_codec.dart';
import 'package:reev_session_pane/src/logic/subagent_model_label.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/timeline_summary.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';

/// Echo stub: `id k=v k=v` in insertion order, so expectations pin the exact
/// keys and values a surface would hand to intl.
String fmt(String id, [Map<String, Object>? values]) =>
    values == null ? id : '$id ${values.entries.map((e) => '${e.key}=${e.value}').join(' ')}';

TimelinePill agentPill(String key, String laneId) => TimelinePill(
      key: key,
      lane: LaneRef(id: laneId, laneClass: LaneClass.agent),
      laneClass: LaneClass.agent,
      status: null,
      stepIds: const [],
    );

TimelineStation station(
  String id, {
  int rounds = 0,
  bool onLoop = false,
  List<TimelinePill> pills = const [],
  TimelineHole? hole,
}) =>
    TimelineStation(
      id: id,
      naming: PhaseNaming(id: id),
      pills: pills,
      status: null,
      visited: false,
      rounds: rounds,
      onLoop: onLoop,
      track: 0,
      hole: hole,
    );

WorkflowTimelineModel model({List<TimelineStation> stations = const [], ({int agents})? draft}) =>
    WorkflowTimelineModel(
      stations: stations,
      rails: const [],
      arcs: const [],
      bands: const [],
      runningIndex: null,
      live: false,
      draft: draft,
    );

void main() {
  group('model_picker_codec', () {
    test('parses provider/model and provider/model\$level', () {
      final a = parseModelPickerValue('prov/mod');
      expect(a.providerId, 'prov');
      expect(a.modelId, 'mod');
      expect(a.reasoningLevel, isNull);
      final b = parseModelPickerValue('prov/mod\$high');
      expect(b.modelId, 'mod');
      expect(b.reasoningLevel, 'high');
    });

    test('splits at the FIRST slash: the model segment keeps slashes', () {
      final p = parseModelPickerValue('prov/mod/extra');
      expect(p.providerId, 'prov');
      expect(p.modelId, 'mod/extra');
    });

    test('rejects missing provider or model segments', () {
      expect(() => parseModelPickerValue('nomodel'), throwsFormatException);
      expect(() => parseModelPickerValue('/mod'), throwsFormatException);
      expect(() => parseModelPickerValue('prov/'), throwsFormatException);
    });

    test('a "\$" at the model segment\'s edges stays part of the model id', () {
      // model-selection.ts: a level only exists when "\$" splits the rest
      // into two non-empty segments.
      expect(parseModelPickerValue('prov/\$low').modelId, '\$low');
      expect(parseModelPickerValue('prov/mod\$').modelId, 'mod\$');
    });

    test('custom: values decode before the canonical parse', () {
      expect(encodeCustomModelValue('p', 'm'), 'custom:p:m');
      expect(encodeCustomModelValue('p'), 'custom:p');
      expect(encodeCustomModelValue('my prov', 'm x'), 'custom:my%20prov:m%20x');
      final decoded = parseModelPickerValue('custom:my%20prov:m%20x');
      expect(decoded.providerId, 'my prov');
      expect(decoded.modelId, 'm x');
      final legacy = parseModelPickerValue('custom:builtin:zai:glm-4.6');
      expect(legacy.providerId, 'builtin:zai');
      expect(legacy.modelId, 'glm-4.6');
    });

    test('format is the inverse', () {
      expect(
        formatModelPickerValue(
            const ParsedModelPicker(providerId: 'p', modelId: 'm', reasoningLevel: 'low')),
        'p/m\$low',
      );
      expect(formatModelPickerValue(const ParsedModelPicker(providerId: 'p', modelId: 'm')), 'p/m');
    });

    test('label: resolved provider name wins, else bare modelId (never the id)', () {
      expect(formatProviderModelLabel('p1', 'Acme', 'gpt-x'), 'Acme/gpt-x');
      expect(formatProviderModelLabel('p1', null, 'gpt-x'), 'gpt-x');
      expect(formatProviderModelLabel('p1', '', 'gpt-x'), 'gpt-x');
      // Built-in plan families never fold the plan word into the model name.
      expect(
        formatProviderModelLabel('account:zai-start-plan', 'Z.ai Start Plan', 'glm-4.6'),
        'glm-4.6',
      );
    });
  });

  group('subagent_model_label', () {
    const deps = WorkflowSubagentModelDeps(
      formatMessage: fmt,
      providerName: _providerName,
    );

    test('resolved provider name joins the model id', () {
      final label = describeWorkflowSubagentModel('p1/gpt-x', deps);
      expect(label.name, 'Acme/gpt-x');
      expect(label.canonical, 'p1/gpt-x');
      expect(label.level, isNull);
    });

    test('a provider "name" equal to the id is blocked as no name', () {
      final label = describeWorkflowSubagentModel(
        'p2/gpt-x',
        const WorkflowSubagentModelDeps(formatMessage: fmt, providerName: _selfName),
      );
      expect(label.name, 'gpt-x');
    });

    test('unparseable strings fall back to the bare model segment', () {
      expect(describeWorkflowSubagentModel('weird', deps).name, 'weird');
      // A parse failure keeps the human-readable middle only when there is
      // one; otherwise the canonical string itself.
      expect(describeWorkflowSubagentModel('p1/', deps).name, 'p1/');
      expect(describeWorkflowSubagentModel('/gpt-x', deps).name, '/gpt-x');
    });

    test('level: raw without a table entry, localized with one', () {
      final raw = describeWorkflowSubagentModel('p1/gpt-x\$turbo', deps);
      expect(raw.level, 'turbo');
      final localized = describeWorkflowSubagentModel(
        'p1/gpt-x\$high',
        WorkflowSubagentModelDeps(
          formatMessage: fmt,
          providerName: _providerName,
          thoughtLevelLabelId: (level) => level == 'high' ? 'thought.level.high' : null,
        ),
      );
      expect(localized.level, 'thought.level.high');
      expect(localized.name, 'Acme/gpt-x');
    });

    test('text and tooltip share the one sentence; canonical only in tooltip', () {
      final label = describeWorkflowSubagentModel('p1/gpt-x\$high', deps);
      // The default table maps high -> its thoughtLevel message id (echoed
      // by fmt); a level without a table entry would stay raw.
      expect(workflowSubagentModelText(fmt, label),
          'chat.toolCall.workflow.subagentModel.withLevel level=chat.toolbar.thoughtLevel.value.high model=Acme/gpt-x');
      expect(
        workflowSubagentModelTooltip(fmt, label),
        'chat.toolCall.workflow.subagentModel.tooltip '
        'model=chat.toolCall.workflow.subagentModel.withLevel level=chat.toolbar.thoughtLevel.value.high model=Acme/gpt-x'
        '\np1/gpt-x\$high',
      );
    });

    test('card label is absent without a run model', () {
      expect(workflowSubagentModelCardLabel(null, deps), isNull);
      final card = workflowSubagentModelCardLabel('p1/gpt-x', deps)!;
      expect(card.name, 'Acme/gpt-x');
      expect(card.title, contains('\np1/gpt-x'));
    });

    test('actor labels key by siteId@ordinal and skip run-model actors', () {
      final labels = workflowActorModelLabels(
        [
          (siteId: 's1', ordinal: 2, model: 'p1/gpt-x'),
          (siteId: 's1', ordinal: 3, model: null),
        ],
        deps,
      );
      expect(labels.keys, ['s1@2']);
      expect(labels['s1@2']!.name, 'Acme/gpt-x');
      expect(labels['s1@2']!.canonical, 'p1/gpt-x');
    });
  });

  group('timeline_summary', () {
    test('groupDigits comma-groups Western digits', () {
      expect(groupDigits(0), '0');
      expect(groupDigits(999), '999');
      expect(groupDigits(42118), '42,118');
      expect(groupDigits(1000000), '1,000,000');
    });

    test('timelineCounts: distinct agent lanes, draft overrides, steps from graph', () {
      final m = model(stations: [
        station('p1', pills: [agentPill('a', 'a1'), agentPill('b', 'a1')]),
        station('p2', pills: [
          agentPill('c', 'a2'),
          TimelinePill(
            key: 'w',
            lane: const LaneRef(id: 'w1', laneClass: LaneClass.workspace),
            laneClass: LaneClass.workspace,
            status: null,
            stepIds: const [],
          ),
        ]),
      ]);
      final graph = WorkflowGraph(steps: const [
        WorkflowStep(id: 's1', kind: 'ask', lane: 'a1', phase: 'p1'),
        WorkflowStep(id: 's2', kind: 'ask', lane: 'a2', phase: 'p2'),
      ]);
      final counts = timelineCounts(m, graph);
      expect(counts.agents, 2);
      expect(counts.phases, 2);
      expect(counts.steps, 2);
      expect(timelineCounts(model(draft: (agents: 5)), null).agents, 5);
    });

    test('timelineRounds: max rounds among on-loop stations', () {
      expect(timelineRounds(model(stations: [station('a', rounds: 3)])), 0);
      expect(
        timelineRounds(model(stations: [
          station('a', rounds: 2, onLoop: true),
          station('b', rounds: 4, onLoop: true),
        ])),
        4,
      );
    });

    test('workflowPhasesDetail: open holes are not phases, filled holes are', () {
      final m = model(stations: [
        station('p1'),
        station('p2'),
        station('p3'),
        station('h1', hole: const TimelineHole(siteId: 'h1', state: TimelineHoleState.open)),
        station('h2', hole: const TimelineHole(siteId: 'h2', state: TimelineHoleState.filled)),
      ]);
      expect(
        workflowPhasesDetail(fmt, m, null),
        'chat.toolCall.workflow.card.phases count=4 '
        '\u00b7 chat.toolCall.workflow.card.hole count=1',
      );
      expect(
        workflowPhasesDetail(fmt, model(stations: [station('p1')]), null),
        'chat.toolCall.workflow.card.phase count=1',
      );
    });

    test('workflowHeaderDetail: phases . agents [ . model name]', () {
      final m = model(stations: [station('p1', pills: [agentPill('a', 'a1')])]);
      expect(
        workflowHeaderDetail(fmt, m, null, null),
        'chat.toolCall.workflow.card.phase count=1 '
        '\u00b7 chat.toolCall.workflow.card.agent count=1',
      );
      const run = WorkflowRun(
        status: RunStatus.running,
        actors: [
          WorkflowRunActor(siteId: 's', ordinal: 1, status: 'running'),
          WorkflowRunActor(siteId: 's', ordinal: 2, status: 'done'),
        ],
      );
      expect(
        workflowHeaderDetail(fmt, m, null, run, 'Acme/gpt-x'),
        'chat.toolCall.workflow.card.phase count=1 '
        '\u00b7 chat.toolCall.workflow.card.agentWorking count=1'
        ' \u00b7 Acme/gpt-x',
      );
    });

    test('workflowCardDetail: null model absent; title is the shared tooltip', () {
      expect(workflowCardDetail(fmt, null, null, null), isNull);
      final m = model(stations: [station('p1')]);
      const run = WorkflowRun(status: RunStatus.completed, subagentModel: 'p1/gpt-x');
      final detail = workflowCardDetail(
        fmt,
        m,
        null,
        run,
        deps: const WorkflowSubagentModelDeps(formatMessage: fmt, providerName: _providerName),
      )!;
      expect(detail.detail, endsWith(' \u00b7 Acme/gpt-x'));
      expect(detail.title, contains('\np1/gpt-x'));
      expect(workflowCardDetail(fmt, m, null, const WorkflowRun(status: RunStatus.completed))!
          .title, isNull);
    });

    test('workflowRunStepCounts: table plus out-of-table settled instances', () {
      const run = WorkflowRun(
        status: RunStatus.running,
        nodes: [
          WorkflowRunNode(siteId: 'a', phase: 'settled'),
          WorkflowRunNode(siteId: 'b', phase: 'settled'),
          WorkflowRunNode(siteId: 'c', phase: 'running'),
        ],
        unlistedByPhase: [WorkflowRunUnlistedBucket(phaseName: 'build', settled: 4)],
      );
      final counts = workflowRunStepCounts(run);
      expect(counts.settled, 6);
      expect(counts.total, 7);
    });

    test('workflowSummaryParts: terminal run with tokens, rounds, artifacts', () {
      final m = model(stations: [
        station('p1', pills: [agentPill('a', 'a1')]),
        station('p2', rounds: 3, onLoop: true),
      ]);
      const run = WorkflowRun(
        status: RunStatus.completed,
        actors: [
          WorkflowRunActor(siteId: 's', ordinal: 1),
          WorkflowRunActor(siteId: 's', ordinal: 2),
          WorkflowRunActor(siteId: 's', ordinal: 3),
        ],
        nodes: [WorkflowRunNode(siteId: 'a', phase: 'settled')],
        spentTokens: 42118,
        artifactCount: 2,
      );
      final parts = workflowSummaryParts(fmt, m, run, subagentModelName: 'Acme/gpt-x');
      expect(parts, [
        'chat.toolCall.workflow.run.subagentModel.label model=Acme/gpt-x',
        'chat.toolCall.workflow.card.agents count=3',
        'chat.toolCall.workflow.card.steps done=1 total=1',
        'chat.toolCall.workflow.card.tokens count=42,118',
        'chat.toolCall.workflow.card.rounds count=3',
        'chat.toolCall.workflow.card.artifacts count=2',
      ]);
    });

    test('workflowSummaryParts: active run counts working, singular round', () {
      final m = model(stations: [station('p1', rounds: 2, onLoop: true)]);
      const run = WorkflowRun(
        status: RunStatus.running,
        actors: [WorkflowRunActor(siteId: 's', ordinal: 1, status: 'running')],
        spentTokens: 5,
      );
      final parts = workflowSummaryParts(fmt, m, run, tokens: false);
      expect(parts, [
        'chat.toolCall.workflow.card.agentWorking count=1',
        'chat.toolCall.workflow.card.steps done=0 total=0',
        'chat.toolCall.workflow.card.round count=2',
      ]);
    });
  });
}

String? _providerName(String providerId) => providerId == 'p1' ? 'Acme' : null;
String? _selfName(String providerId) => providerId;
