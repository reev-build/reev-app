import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/subagent_model_label.dart';
import 'package:reev_session_pane/src/logic/workflow_artifacts.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/logic/workflow_settings_change.dart';
import 'package:reev_session_pane/src/widgets/group_open_memo.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/run_digest.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/settings_change_row.dart';

Widget wrap(Widget child,
    {Size size = const Size(500, 700), Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: MediaQuery(
      data: MediaQueryData(size: size),
      child: Scaffold(
        body: SizedBox(width: size.width, child: SingleChildScrollView(child: child)),
      ),
    ),
  );
}

WorkflowSubagentModelDeps deps() => WorkflowSubagentModelDeps(
      formatMessage: (id, [values]) {
        var text = _en[id]!;
        values?.forEach((k, v) => text = text.replaceAll('{$k}', '$v'));
        return text;
      },
    );

const _en = {
  'chatToolCallWorkflowSettingsChangeKind': 'Settings changed',
  'chatToolCallWorkflowSettingsChangeModel': 'subagents on {model}',
  'chatToolCallWorkflowSettingsChangeModelSession':
      'subagents back on the session model',
  'chatToolCallWorkflowSettingsChangeLimit': 'at most {n} at once',
  'chatToolCallWorkflowSettingsChangeLimitDefault': 'limit back to the default',
  'chatWorkflowLaunchSettingsModel': 'Subagent model',
  'chatWorkflowLaunchSettingsLimit': 'Max concurrency',
  'chatWorkflowLaunchSettingsSessionModel': 'session model',
  'chatWorkflowLaunchSettingsDefaultLimit': 'default',
  'chatWorkflowLaunchSettingsDefaultLimitValue': 'default {n}',
};

WorkflowStep step(String id, String phase) =>
    WorkflowStep(id: id, kind: 'ask', lane: 'a1', phase: phase);

WorkflowGraph linear() => WorkflowGraph(
      steps: [step('s1', 'p1'), step('s2', 'p2')],
      lanes: const [WorkflowLane(id: 'a1', name: 'writer')],
      participants: [
        WorkflowParticipant(id: 'pa1', lane: 'a1', phase: 'p1', steps: ['s1']),
        WorkflowParticipant(id: 'pa2', lane: 'a1', phase: 'p2', steps: ['s2']),
      ],
      phases: const [
        WorkflowPhase(id: 'p1', name: 'plan'),
        WorkflowPhase(id: 'p2', name: 'build'),
      ],
      phaseEdges: const [WorkflowPhaseEdge(from: 'p1', to: 'p2')],
    );

WorkflowRun runningRun() => WorkflowRun(
      status: RunStatus.running,
      currentPhase: 'build',
      phases: const [
        WorkflowRunPhaseEntry(name: 'plan'),
        WorkflowRunPhaseEntry(name: 'build'),
      ],
      nodes: const [
        WorkflowRunNode(
            siteId: 's1',
            phase: 'settled',
            outcome: 'done',
            actorSiteId: 'a1',
            actorOrdinal: 1),
        WorkflowRunNode(
            siteId: 's2', phase: 'executing', actorSiteId: 'a1', actorOrdinal: 1),
      ],
      actors: const [
        WorkflowRunActor(siteId: 'a1', ordinal: 1, name: 'ada', sessionId: 's'),
      ],
    );

void main() {
  group('settings change logic', () {
    test('segments: model first, limit second; untouched settings absent', () {
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(subagentModelTo: 'prov/claude-sonnet-4-5'),
            deps()),
        ['subagents on claude-sonnet-4-5'],
      );
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(maxConcurrencyTo: 4), deps()),
        ['at most 4 at once'],
      );
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(
                subagentModelTo: 'prov/claude-sonnet-4-5',
                maxConcurrencyFrom: 2,
                maxConcurrencyTo: 9,
                ceiling: 13),
            deps()),
        ['subagents on claude-sonnet-4-5', 'at most 9 at once'],
      );
    });

    test('segments: absent or default limit reads "back to the default"', () {
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(
                maxConcurrencyFrom: 4, ceiling: 13),
            deps()),
        ['limit back to the default'],
      );
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(
                maxConcurrencyFrom: 4, maxConcurrencyTo: 13, ceiling: 13),
            deps()),
        ['limit back to the default'],
      );
      // Above the default says its own number.
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(
                maxConcurrencyFrom: 4, maxConcurrencyTo: 20, ceiling: 13),
            deps()),
        ['at most 20 at once'],
      );
    });

    test('segments: model to absent reads "session model"', () {
      expect(
        workflowSettingsChangeSegments(
            const WorkflowSettingsAmendMeta(
                subagentModelFrom: 'prov/claude-sonnet-4-5'),
            deps()),
        ['subagents back on the session model'],
      );
    });

    test('provenance rows: absent ends write the default words', () {
      final rows = workflowSettingsProvenanceRows(
        const WorkflowSettingsAmendMeta(
          subagentModelTo: 'prov/claude-sonnet-4-5',
          maxConcurrencyFrom: 13,
          maxConcurrencyTo: 4,
          ceiling: 13,
        ),
        deps(),
      );
      expect(rows.map((r) => r.key), ['model', 'limit']);
      expect(rows[0].label, 'Subagent model');
      expect(rows[0].value, 'session model → claude-sonnet-4-5');
      expect(rows[1].label, 'Max concurrency');
      expect(rows[1].value, 'default 13 → 4');
    });
  });

  group('settings change row', () {
    testWidgets('kind + segments joined by dots; time when given',
        (t) async {
      await t.pumpWidget(wrap(WorkflowSettingsChangeRow(
        amend: const WorkflowSettingsAmendMeta(
            subagentModelTo: 'prov/claude-sonnet-4-5',
            maxConcurrencyFrom: 2,
            maxConcurrencyTo: 4),
        atMs: DateTime(2026, 12, 3, 9, 41).millisecondsSinceEpoch,
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-settings-change-row')),
          findsOneWidget);
      expect(find.text('Settings changed'), findsOneWidget);
      expect(find.text('subagents on claude-sonnet-4-5'), findsOneWidget);
      expect(find.text('at most 4 at once'), findsOneWidget);
      expect(find.text('09:41'), findsOneWidget);
    });

    testWidgets('no time when absent', (t) async {
      await t.pumpWidget(wrap(const WorkflowSettingsChangeRow(
        amend: WorkflowSettingsAmendMeta(maxConcurrencyTo: 4),
      )));
      await t.pump();
      expect(find.text('09:41'), findsNothing);
      expect(find.text('at most 4 at once'), findsOneWidget);
    });
  });

  group('run digest', () {
    testWidgets('degraded: no summary = neutral single line', (t) async {
      await t.pumpWidget(wrap(const WorkflowRunDigest(
          name: 'sprint-plan', runId: 'run-1', graph: null)));
      await t.pump();
      expect(find.text('sprint-plan'), findsOneWidget);
      expect(find.text('Workflow ended'), findsOneWidget); // ended kind word
      expect(find.byKey(const Key('workflow-digest-plot')), findsNothing);
      expect(find.byKey(const Key('workflow-digest-cancel')), findsNothing);
      expect(find.byKey(const Key('workflow-digest-resume')), findsNothing);
    });

    testWidgets('live run: rail, running kind, cancel; tap toggles pills',
        (t) async {
      var cancels = 0;
      await t.pumpWidget(wrap(WorkflowRunDigest(
        name: 'sprint-plan',
        runId: 'run-1',
        graph: linear(),
        summary:
            WorkflowRunDigestSummary(runId: 'run-1', run: runningRun()),
        onCancel: () async {
          cancels++;
          return null;
        },
      )));
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      expect(find.byKey(const Key('workflow-digest-plot')), findsOneWidget);
      final adaExpanded = t.widgetList(find.text('ada')).length;
      expect(adaExpanded, greaterThan(0)); // pill visible when expanded
      expect(find.byKey(const Key('workflow-digest-cancel')), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-digest-cancel')));
      expect(cancels, 1);

      // Blank-area tap collapses: stage line stays, agents hide.
      await t.tap(find.text('plan'), warnIfMissed: false);
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      expect(find.byKey(const Key('workflow-digest-plot')), findsOneWidget);
      expect(t.widgetList(find.text('ada')).length, lessThan(adaExpanded));
    });

    testWidgets('a collapsed digest stays collapsed after its row remounts',
        (t) async {
      // The lazy list disposes a row scrolled far away; the memo outlives it.
      final memo = GroupOpenStore();
      Widget digest() => GroupOpenMemo(
            memo: memo,
            child: WorkflowRunDigest(
              name: 'sprint-plan',
              runId: 'run-1',
              graph: linear(),
              summary:
                  WorkflowRunDigestSummary(runId: 'run-1', run: runningRun()),
            ),
          );
      await t.pumpWidget(wrap(digest()));
      await t.pump(const Duration(milliseconds: 400));
      final expanded = t.widgetList(find.text('ada')).length;
      await t.tap(find.text('plan'), warnIfMissed: false);
      await t.pump(const Duration(milliseconds: 400));
      final collapsed = t.widgetList(find.text('ada')).length;
      expect(collapsed, lessThan(expanded));

      await t.pumpWidget(wrap(const SizedBox.shrink())); // row disposed
      await t.pumpWidget(wrap(digest())); // row built again
      await t.pump(const Duration(milliseconds: 400));
      expect(t.widgetList(find.text('ada')).length, collapsed,
          reason: 'still collapsed');
    });

    testWidgets('resumable run shows Resume; Stop hidden when not running',
        (t) async {
      var resumes = 0;
      const run = WorkflowRun(status: RunStatus.stopped, resumable: true);
      await t.pumpWidget(wrap(WorkflowRunDigest(
        name: 'sprint-plan',
        runId: 'run-1',
        summary: const WorkflowRunDigestSummary(runId: 'run-1', run: run),
        onResume: () async => resumes++,
        onCancel: () async => null,
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-digest-resume')), findsOneWidget);
      expect(find.byKey(const Key('workflow-digest-cancel')), findsNothing);
      await t.tap(find.text('Resume run'));
      expect(resumes, 1);
    });

    testWidgets('questions chip renders count and opens the run', (t) async {
      var opened = 0;
      await t.pumpWidget(wrap(WorkflowRunDigest(
        name: 'sprint-plan',
        runId: 'run-1',
        summary:
            WorkflowRunDigestSummary(runId: 'run-1', run: runningRun()),
        pendingQuestions: 2,
        onOpenRun: ({phaseId}) => opened++,
      )));
      await t.pump();
      expect(
          find.byKey(const Key('workflow-digest-questions')), findsOneWidget);
      expect(find.text('2 questions'), findsOneWidget);
      await t.tap(find.byKey(const Key('workflow-digest-questions')));
      expect(opened, 1);
    });

    testWidgets('artifact strip rides the card when artifacts are given',
        (t) async {
      await t.pumpWidget(wrap(WorkflowRunDigest(
        name: 'sprint-plan',
        runId: 'run-1',
        summary:
            WorkflowRunDigestSummary(runId: 'run-1', run: runningRun()),
        artifacts: const [
          WorkflowCompletionArtifact(
              id: 'a1', kind: WorkflowArtifactKind.file, title: 'Report'),
        ],
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-digest-artifacts')),
          findsOneWidget);
      expect(find.text('Report'), findsOneWidget);
    });

    testWidgets('truncated notice only when shown < total', (t) async {
      await t.pumpWidget(wrap(WorkflowRunDigest(
        name: 'sprint-plan',
        runId: 'run-1',
        graph: linear(),
        summary: WorkflowRunDigestSummary(
            runId: 'run-1', run: runningRun(), truncated: true, nodesTotal: 40),
      )));
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      expect(find.byKey(const Key('workflow-digest-truncated')), findsOneWidget);
      expect(find.text('Details shown for 2 of 40 steps'), findsOneWidget);

      // Small-table caps set the bit too; shown == total stays silent.
      await t.pumpWidget(wrap(WorkflowRunDigest(
        name: 'sprint-plan',
        runId: 'run-1',
        graph: linear(),
        summary: WorkflowRunDigestSummary(
            runId: 'run-1', run: runningRun(), truncated: true, nodesTotal: 2),
      )));
      await t.pump();
      expect(find.byKey(const Key('workflow-digest-truncated')), findsNothing);
    });

    testWidgets('Arabic smoke: digest + settings row render', (t) async {
      await t.pumpWidget(wrap(
          Column(children: [
            const WorkflowSettingsChangeRow(
                amend: WorkflowSettingsAmendMeta(maxConcurrencyTo: 4)),
            WorkflowRunDigest(
                name: 'خطة', runId: 'run-1', summary: null),
          ]),
          locale: const Locale('ar')));
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      expect(find.text('تم تعديل الإعدادات'), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  });
}
