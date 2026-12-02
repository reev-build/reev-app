import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_permission.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/workflow_timeline.dart';

Widget wrap(Widget child, {Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    theme: ReevTheme.zaiDark(),
    home: Scaffold(
      body: SingleChildScrollView(
        child: SizedBox(width: 390, child: child),
      ),
    ),
  );
}

const graph = WorkflowGraph(
  steps: [
    WorkflowStep(id: 's1', kind: 'ask', lane: 'a1', phase: 'p1'),
    WorkflowStep(id: 's2', kind: 'world-read', lane: 'workspace', phase: 'p1'),
  ],
  lanes: [WorkflowLane(id: 'a1'), WorkflowLane(id: 'a2')],
  participants: [
    WorkflowParticipant(
        id: 'c1', lane: 'a1', phase: 'p1', steps: ['s1'], many: true),
    WorkflowParticipant(id: 'c2', lane: 'workspace', phase: 'p1', steps: ['s2']),
  ],
  handoffs: [WorkflowHandoff(from: 'c1', to: 'c2')],
  phases: [WorkflowPhase(id: 'p1', name: 'plan')],
  holes: [WorkflowDisplayHole(siteId: 'h1')],
);

void main() {
  testWidgets('create with graph: header + timeline + closed script', (t) async {
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r1',
        displayKind: 'create_workflow',
        causalityGraph: graph,
        input: {'name': 'content-pipeline', 'script': 'ask x\nrun y'},
      ),
    )));
    await t.pump();
    expect(find.text('Run this workflow?'), findsOneWidget);
    expect(find.text('content-pipeline'), findsOneWidget);
    expect(find.byType(WorkflowTimeline), findsOneWidget);
    // Detail routes through the CLDR plural adapter (one phase).
    expect(find.textContaining('1 phase'), findsWidgets);
    // Graph present: script starts closed.
    expect(find.text('Show full script'), findsOneWidget);
    expect(find.byKey(const Key('workflow-script-code')), findsNothing);
    await t.tap(find.byKey(const Key('workflow-script-toggle')));
    await t.pump();
    expect(find.text('Hide full script'), findsOneWidget);
    expect(find.byKey(const Key('workflow-script-code')), findsOneWidget);
    expect(find.text('1'), findsWidgets); // line numbers
  });

  testWidgets('no graph: script starts open, no timeline', (t) async {
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r2',
        displayKind: 'create_workflow',
        input: {'name': 'solo', 'script': 'ask x'},
      ),
    )));
    await t.pump();
    expect(find.byType(WorkflowTimeline), findsNothing);
    expect(find.byKey(const Key('workflow-script-code')), findsOneWidget);
    expect(find.text('Hide full script'), findsOneWidget);
  });

  testWidgets('script open resets when the request id changes', (t) async {
    const req1 = WorkflowPermissionRequest(
      requestId: 'r3',
      displayKind: 'create_workflow',
      causalityGraph: graph,
      input: {'script': 'ask x'},
    );
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(request: req1)));
    await t.pump();
    await t.tap(find.byKey(const Key('workflow-script-toggle')));
    await t.pump();
    expect(find.byKey(const Key('workflow-script-code')), findsOneWidget);
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r4',
        displayKind: 'create_workflow',
        causalityGraph: graph,
        input: {'script': 'ask x'},
      ),
    )));
    await t.pump();
    expect(find.byKey(const Key('workflow-script-code')), findsNothing);
  });

  testWidgets('fill request: hole title, hole name, narrowed timeline',
      (t) async {
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r5',
        kind: 'fillWorkflowHole',
        displayKind: 'create_workflow',
        causalityGraph: graph,
        input: {
          'run_id': 'run-9',
          'hole_id': 'h1',
          'hole': {'name': 'draft intro'},
        },
      ),
    )));
    await t.pump();
    expect(find.text('Fill this hole?'), findsOneWidget);
    expect(find.text('draft intro'), findsWidgets);
    expect(find.byType(WorkflowTimeline), findsOneWidget);
    // Open holes chips from the graph.
    expect(find.byKey(const Key('workflow-permission-holes')), findsOneWidget);
    expect(find.byKey(const Key('workflow-permission-hole-h1')), findsOneWidget);
  });

  testWidgets('amend request: lineage row with live predecessor warning',
      (t) async {
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r6',
        kind: 'amendWorkflow',
        input: {
          'run_id': 'nightly-run',
          'predecessor': {'status': 'running', 'script_inherited': true},
        },
      ),
    )));
    await t.pump();
    expect(find.text('Amend this workflow?'), findsOneWidget);
    expect(find.byKey(const Key('workflow-amend-lineage')), findsOneWidget);
    expect(find.text('nightly-run'), findsOneWidget);
    expect(find.textContaining('script unchanged'), findsOneWidget);
    expect(find.textContaining('still running, will be stopped'),
        findsOneWidget);
  });

  testWidgets('saved source badge: label, name, path, args grid', (t) async {
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r7',
        input: {
          'saved': {
            'name': 'weekly-digest',
            'path': 'workflows/weekly.md',
            'scope': 'project',
            'args': {'topic': 'ai', 'count': 3},
          },
        },
      ),
    )));
    await t.pump();
    expect(find.byKey(const Key('workflow-saved-source')), findsOneWidget);
    expect(find.text('Saved workflow · project'), findsOneWidget);
    expect(find.text('weekly-digest'), findsOneWidget);
    expect(find.text('workflows/weekly.md'), findsOneWidget);
    expect(find.text('topic'), findsOneWidget);
    expect(find.text('ai'), findsOneWidget);
    expect(find.text('3'), findsOneWidget);
  });

  testWidgets('plain settings when adjustable_settings is absent', (t) async {
    await t.pumpWidget(wrap(const WorkflowPermissionBlock(
      request: WorkflowPermissionRequest(
        requestId: 'r8',
        input: {'max_concurrency': 2, 'subagent_model': 'openai/gpt-5'},
      ),
    )));
    await t.pump();
    expect(find.text('At most 2 subagents at once'), findsOneWidget);
    expect(find.text('Subagents run on gpt-5'), findsOneWidget);
  });

  testWidgets('adjustable settings: stepper reports content change',
      (t) async {
    Object? reported;
    var calls = 0;
    await t.pumpWidget(wrap(StatefulBuilder(
      builder: (context, setState) => WorkflowPermissionBlock(
        request: const WorkflowPermissionRequest(
          requestId: 'r9',
          input: {
            'adjustable_settings': {
              'subagent_model': true,
              'concurrency_ceiling': 13,
            },
          },
        ),
        onSettingsChange: (draft) {
          calls++;
          reported = draft;
        },
      ),
    )));
    await t.pump();
    expect(find.text('13'), findsOneWidget);
    // No catalog: the model line is the no-catalog sentence, never a menu.
    expect(find.text('Subagents stay on the session model'), findsOneWidget);
    await t.tap(find.byKey(const Key('workflow-permission-settings-bound-increase')));
    await t.pump();
    expect(calls, greaterThan(0));
    expect(reported, isNotNull);
  });

  testWidgets('Arabic: plural detail through the six-form table', (t) async {
    await t.pumpWidget(wrap(
        const WorkflowPermissionBlock(
          request: WorkflowPermissionRequest(
            requestId: 'r10',
            displayKind: 'create_workflow',
            causalityGraph: graph,
            input: {'name': 'content-pipeline'},
          ),
        ),
        locale: const Locale('ar')));
    await t.pump();
    expect(find.text('تشغيل مسار العمل هذا؟'), findsOneWidget);
    expect(find.textContaining('مرحلة'), findsWidgets);
  });
}
