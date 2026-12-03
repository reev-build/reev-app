import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/workflow_ask_settings.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/logic/workflow_run_settings.dart';
import 'package:reev_session_pane/src/logic/workflow_settings_model_choices.dart';

String fmt(String id, [Map<String, Object>? values]) =>
    values == null ? id : '$id ${values.entries.map((e) => '${e.key}=${e.value}').join(' ')}';

void main() {
  group('workflow_run_settings', () {
    test('workflowSessionModelOf: persisted selection first, else trimmed projection', () {
      expect(
        workflowSessionModelOf(
          modelSelection: (providerId: 'p1', modelId: 'm1'),
          provider: 'p2',
          model: 'm2',
        ),
        (providerId: 'p1', modelId: 'm1'),
      );
      expect(
        workflowSessionModelOf(provider: ' p2 ', model: ' m2 '),
        (providerId: 'p2', modelId: 'm2'),
      );
      expect(workflowSessionModelOf(provider: ' ', model: 'm2'), isNull);
      expect(workflowSessionModelOf(provider: 'p2', model: ''), isNull);
    });

    test('isWorkflowRunConfigurable by status', () {
      expect(isWorkflowRunConfigurable(null), false);
      expect(isWorkflowRunConfigurable(const WorkflowRun(status: RunStatus.pending)), true);
      expect(isWorkflowRunConfigurable(const WorkflowRun(status: RunStatus.running)), true);
      expect(isWorkflowRunConfigurable(const WorkflowRun(status: RunStatus.errored)), true);
      expect(isWorkflowRunConfigurable(const WorkflowRun(status: RunStatus.completed)), false);
      expect(isWorkflowRunConfigurable(const WorkflowRun(status: RunStatus.stopped)), true);
      expect(
        isWorkflowRunConfigurable(
            const WorkflowRun(status: RunStatus.stopped, supersededBy: 'run-2')),
        false,
      );
      expect(
        isWorkflowRunConfigurable(
            const WorkflowRun(status: RunStatus.stopped, stopReason: 'superseded')),
        false,
      );
    });

    test('default concurrency reads only concurrencyCeiling', () {
      expect(workflowRunDefaultConcurrency(const WorkflowRun(status: RunStatus.running)), isNull);
      expect(
        workflowRunDefaultConcurrency(
            const WorkflowRun(status: RunStatus.running, concurrencyCeiling: 4)),
        4,
      );
    });

    test('modelOf: empty is session; a bad string stays a findable-nothing model', () {
      expect(workflowRunSettingsModelOf(null), const SessionSettingsModel());
      expect(workflowRunSettingsModelOf('  '), const SessionSettingsModel());
      expect(
        workflowRunSettingsModelOf('p/m\$low'),
        const ConcreteSettingsModel(providerId: 'p', modelId: 'm', level: 'low'),
      );
      expect(
        workflowRunSettingsModelOf('???'),
        const ConcreteSettingsModel(providerId: '', modelId: '???'),
      );
    });

    test('canonical: session has none; empty provider keeps the raw string', () {
      expect(workflowRunSettingsModelCanonical(const SessionSettingsModel()), isNull);
      expect(
        workflowRunSettingsModelCanonical(
            const ConcreteSettingsModel(providerId: 'p', modelId: 'm', level: 'low')),
        'p/m\$low',
      );
      expect(
        workflowRunSettingsModelCanonical(const ConcreteSettingsModel(providerId: '', modelId: '???')),
        '???',
      );
    });

    test('initial draft: own bound, else the default, else null', () {
      expect(
        initialWorkflowRunSettingsDraft(
          const WorkflowRun(
            status: RunStatus.running,
            subagentModel: 'p/m',
            concurrencyLimit: 3,
            concurrencyCeiling: 4,
          ),
        ).bound,
        3,
      );
      expect(
        initialWorkflowRunSettingsDraft(
                const WorkflowRun(status: RunStatus.running, concurrencyCeiling: 4))
            .bound,
        4,
      );
      expect(
        initialWorkflowRunSettingsDraft(const WorkflowRun(status: RunStatus.running)).bound,
        isNull,
      );
    });

    test('change: nothing changed is null (Apply disabled)', () {
      const draft = WorkflowRunSettingsDraft(
        model: ConcreteSettingsModel(providerId: 'p', modelId: 'm'),
        bound: 5,
      );
      expect(workflowRunSettingsChange(draft, draft, 4), isNull);
    });

    test('change: model edits send the canonical, back to session sends null', () {
      const from = WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: null);
      const to = WorkflowRunSettingsDraft(
        model: ConcreteSettingsModel(providerId: 'p', modelId: 'm', level: 'low'),
        bound: null,
      );
      final change = workflowRunSettingsChange(from, to, 4)!;
      expect(change.hasSubagentModel, true);
      expect(change.subagentModel, 'p/m\$low');
      expect(change.hasMaxConcurrency, false);
      final back = workflowRunSettingsChange(to, from, 4)!;
      expect(back.hasSubagentModel, true);
      expect(back.subagentModel, isNull);
    });

    test('change: only a thinking-level edit still counts as a model change', () {
      const from = WorkflowRunSettingsDraft(
        model: ConcreteSettingsModel(providerId: 'p', modelId: 'm'),
        bound: null,
      );
      const to = WorkflowRunSettingsDraft(
        model: ConcreteSettingsModel(providerId: 'p', modelId: 'm', level: 'high'),
        bound: null,
      );
      final change = workflowRunSettingsChange(from, to, 4)!;
      expect(change.subagentModel, 'p/m\$high');
      expect(change.keyCount, 1);
    });

    test('change: a bound equal to the default sends null; above it a number', () {
      const session = WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: null);
      final raised = workflowRunSettingsChange(
        session,
        const WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 9),
        4,
      )!;
      expect(raised.hasMaxConcurrency, true);
      expect(raised.maxConcurrency, 9);
      // bound 4 -> normalized null (equal to the default): no change at all.
      expect(
        workflowRunSettingsChange(
          session,
          const WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 4),
          4,
        ),
        isNull,
      );
      // own bound 9 -> back to the default: sends null (drop the own bound).
      final dropped = workflowRunSettingsChange(
        const WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 9),
        const WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 4),
        4,
      )!;
      expect(dropped.hasMaxConcurrency, true);
      expect(dropped.maxConcurrency, isNull);
    });

    test('clampWorkflowRunSettingsBound: floor 1, integer, no ceiling', () {
      expect(clampWorkflowRunSettingsBound(0), 1);
      expect(clampWorkflowRunSettingsBound(-3), 1);
      expect(clampWorkflowRunSettingsBound(2.7), 2);
      expect(clampWorkflowRunSettingsBound(999), 999);
    });

    test('consequenceId: only a running run with a concurrency-only change goes live', () {
      const concurrencyOnly = WorkflowRunSettingsChange(hasMaxConcurrency: true, maxConcurrency: 9);
      const modelChange = WorkflowRunSettingsChange(hasSubagentModel: true, subagentModel: 'p/m');
      expect(workflowRunSettingsConsequenceId(RunStatus.running, null), isNull);
      expect(
        workflowRunSettingsConsequenceId(RunStatus.running, concurrencyOnly),
        'chat.toolCall.workflow.run.settings.consequence.concurrencyLive',
      );
      expect(
        workflowRunSettingsConsequenceId(RunStatus.pending, concurrencyOnly),
        'chat.toolCall.workflow.run.settings.consequence.pending',
      );
      expect(
        workflowRunSettingsConsequenceId(RunStatus.running, modelChange),
        'chat.toolCall.workflow.run.settings.consequence.running',
      );
      expect(
        workflowRunSettingsConsequenceId(RunStatus.stopped, modelChange),
        'chat.toolCall.workflow.run.settings.consequence.stopped',
      );
      expect(
        workflowRunSettingsConsequenceId(RunStatus.errored, modelChange),
        'chat.toolCall.workflow.run.settings.consequence.errored',
      );
      expect(
        workflowRunSettingsConsequenceId(RunStatus.completed, modelChange),
        'chat.toolCall.workflow.run.settings.consequence.running',
      );
    });

    test('rejection: accepted and noop are not rejections', () {
      expect(describeWorkflowRunSettingsRejection(const CommandAck(status: 'accepted')), isNull);
      expect(describeWorkflowRunSettingsRejection(const CommandAck(status: 'noop')), isNull);
    });

    test('rejection: capability fault, vocabulary lookup, generic fallback', () {
      final unsupported = describeWorkflowRunSettingsRejection(
        const CommandAck(status: 'rejected', reasonCode: 'fault.command.capabilityUnsupported'),
      )!;
      expect(unsupported.reason, 'unsupported');
      expect(unsupported.code, 'fault.command.capabilityUnsupported');

      final compile = describeWorkflowRunSettingsRejection(
        CommandAck(
          status: 'rejected',
          reasonCode: '${workflowRunSettingsRejectedFaultPrefix}compile_failed',
          message: 'line 3: no such phase',
        ),
      )!;
      expect(compile.reason, 'compile_failed');
      expect(compile.message, 'line 3: no such phase');

      final unknown = describeWorkflowRunSettingsRejection(
        CommandAck(status: 'rejected', reasonCode: '${workflowRunSettingsRejectedFaultPrefix}weird'),
      )!;
      expect(unknown.reason, 'generic');

      final bare = describeWorkflowRunSettingsRejection(const CommandAck(status: 'failed'))!;
      expect(bare.reason, 'generic');
      expect(bare.code, 'failed');
    });

    test('rejection message id and detail: start_failed keeps its detail inline', () {
      const startFailed = WorkflowRunSettingsRejection(
          reason: 'start_failed', code: 'c', message: 'engine refused');
      expect(workflowRunSettingsRejectionMessageId(startFailed),
          'chat.toolCall.workflow.run.settings.rejection.start_failed');
      expect(workflowRunSettingsRejectionDetail(startFailed), isNull);
      const compile = WorkflowRunSettingsRejection(
          reason: 'compile_failed', code: 'c', message: 'line 3');
      expect(workflowRunSettingsRejectionDetail(compile), 'line 3');
    });
  });

  group('workflow_ask_settings', () {
    test('input readers: tolerant of missing and mistyped fields', () {
      expect(readWorkflowSubagentModel({'subagent_model': 'p/m'}), 'p/m');
      expect(readWorkflowSubagentModel({'subagent_model': '  '}), isNull);
      expect(readWorkflowSubagentModel({'other': 1}), isNull);
      expect(readWorkflowSubagentModel('nope'), isNull);
      expect(readWorkflowMaxConcurrency({'max_concurrency': 7}), 7);
      expect(readWorkflowMaxConcurrency({'max_concurrency': 7.0}), 7);
      expect(readWorkflowMaxConcurrency({'max_concurrency': 0}), isNull);
      expect(readWorkflowMaxConcurrency({'max_concurrency': -2}), isNull);
      expect(readWorkflowMaxConcurrency({'max_concurrency': '7'}), isNull);
      expect(readWorkflowMaxConcurrency(null), isNull);
    });

    test('initial draft: the call input, else the default, else null', () {
      final draft = initialWorkflowAskSettingsDraft(
        {'subagent_model': 'p/m', 'max_concurrency': 7},
        4,
      );
      expect(draft.model, const ConcreteSettingsModel(providerId: 'p', modelId: 'm'));
      expect(draft.bound, 7);
      final fromDefault = initialWorkflowAskSettingsDraft(const <String, Object?>{}, 4);
      expect(fromDefault.model, const SessionSettingsModel());
      expect(fromDefault.bound, 4);
      expect(initialWorkflowAskSettingsDraft(const <String, Object?>{}, null).bound, isNull);
    });

    test('content: changed fields under the tool field names, null resets', () {
      const initial = WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 4);
      expect(workflowAskSettingsContent(initial, initial, 4), isNull);
      final content = workflowAskSettingsContent(
        initial,
        const WorkflowRunSettingsDraft(
          model: ConcreteSettingsModel(providerId: 'p', modelId: 'm'),
          bound: 9,
        ),
        4,
      )!;
      expect(content.toJson(), {'subagent_model': 'p/m', 'max_concurrency': 9});
      final reset = workflowAskSettingsContent(
        const WorkflowRunSettingsDraft(
          model: ConcreteSettingsModel(providerId: 'p', modelId: 'm'),
          bound: 9,
        ),
        initial,
        4,
      )!;
      expect(reset.toJson(), {'subagent_model': null, 'max_concurrency': null});
    });

    test('changedLines follows the content keys', () {
      const initial = WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 4);
      expect(workflowAskSettingsChangedLines(initial, initial, 4), (model: false, bound: false));
      expect(
        workflowAskSettingsChangedLines(
          initial,
          const WorkflowRunSettingsDraft(model: SessionSettingsModel(), bound: 9),
          4,
        ),
        (model: false, bound: true),
      );
    });
  });

  group('workflow_settings_model_choices', () {
    WorkflowSettingsModelChoices<String> choices({
      bool ready = true,
      List<ModelSelectGroup> groups = const [],
      ({String providerId, String modelId})? sessionModel,
      String? Function(String providerId, String modelId)? defaultLevel,
    }) =>
        WorkflowSettingsModelChoices<String>(
          formatMessage: fmt,
          sessionModel: sessionModel,
          catalog: WorkflowSettingsModelCatalog<String>(
            ready: ready,
            groups: groups,
            providerName: (id) => id == 'p1' ? 'Acme' : null,
            thoughtOptionFor: ({required providerId, required modelId, currentLevel}) =>
                'thought($providerId/$modelId@$currentLevel)',
            defaultThoughtLevelFor: defaultLevel,
          ),
        );

    const listed = ModelSelectGroup(
      key: 'g1',
      items: [ModelSelectGroupItem(key: 'k1', value: 'custom:p1:gpt-x', name: 'gpt-x')],
    );

    test('loading and noCatalog', () {
      expect(choices(ready: false).loading, true);
      expect(choices(ready: false).noCatalog, false);
      expect(choices(groups: [listed]).loading, false);
      expect(choices().noCatalog, true);
    });

    test('session entry: fallback word, or the session model name plus badge', () {
      final fallback = choices();
      expect(fallback.sessionModelName,
          'chat.toolCall.workflow.run.settings.model.sessionFallback');
      expect(fallback.sessionModelItem.value, workflowSessionModelValue);
      final named = choices(sessionModel: (providerId: 'p1', modelId: 'gpt-x'));
      expect(named.sessionModelName, 'Acme/gpt-x');
      expect(named.sessionBadge, 'chat.toolCall.workflow.run.settings.model.session');
      expect(named.sessionModelItem.badgeLabel, named.sessionBadge);
    });

    test('describe session: placeholder value, session name, never unavailable', () {
      final face = choices(groups: [listed]).describe(const SessionSettingsModel());
      expect(face.value, workflowSessionModelValue);
      expect(face.triggerLabel,
          'chat.toolCall.workflow.run.settings.model.sessionFallback');
      expect(face.unavailable, false);
      expect(face.thoughtOption, isNull);
    });

    test('describe listed model: human label and thought option', () {
      final face = choices(groups: [listed]).describe(
        const ConcreteSettingsModel(providerId: 'p1', modelId: 'gpt-x', level: 'low'),
      );
      expect(face.value, 'custom:p1:gpt-x');
      expect(face.triggerLabel, 'Acme/gpt-x');
      expect(face.unavailable, false);
      expect(face.thoughtOption, 'thought(p1/gpt-x@low)');
    });

    test('describe unlisted: unavailable only once the catalog is ready', () {
      const ghost = ConcreteSettingsModel(providerId: 'p9', modelId: 'gone');
      final ready = choices(groups: [listed]).describe(ghost);
      expect(ready.unavailable, true);
      expect(ready.thoughtOption, isNull);
      final loading = choices(ready: false, groups: [listed]).describe(ghost);
      expect(loading.unavailable, false);
      expect(loading.thoughtOption, isNull);
      // An empty catalog says nothing about availability (noCatalog surface).
      expect(choices().describe(ghost).unavailable, false);
    });

    test('describe unparseable model falls back to the raw string', () {
      final face = choices(groups: [listed]).describe(
        const ConcreteSettingsModel(providerId: '', modelId: '???'),
      );
      expect(face.triggerLabel, '???');
    });

    test('pick: session value, same model keeps level, new model takes default', () {
      final c = choices(
        groups: [listed],
        defaultLevel: (providerId, modelId) => 'default-level',
      );
      expect(
        c.pick(workflowSessionModelValue,
            const ConcreteSettingsModel(providerId: 'p1', modelId: 'gpt-x')),
        const SessionSettingsModel(),
      );
      expect(
        c.pick('p1/gpt-x', const ConcreteSettingsModel(providerId: 'p1', modelId: 'gpt-x', level: 'low')),
        const ConcreteSettingsModel(providerId: 'p1', modelId: 'gpt-x', level: 'low'),
      );
      expect(
        c.pick('p1/gpt-x', const SessionSettingsModel()),
        const ConcreteSettingsModel(providerId: 'p1', modelId: 'gpt-x', level: 'default-level'),
      );
      // Catalog still loading: no default level yet.
      expect(
        choices(ready: false).pick('p1/gpt-x', const SessionSettingsModel()),
        const ConcreteSettingsModel(providerId: 'p1', modelId: 'gpt-x'),
      );
    });
  });
}
