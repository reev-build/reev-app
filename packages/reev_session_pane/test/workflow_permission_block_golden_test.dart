import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_permission.dart';

/// The permission block in one static frame: an amend with graph, holes
/// chips, lineage, adjustable settings and saved badge (script toggled
/// open), then a fill without a graph (script open by default).
Widget goldenSurface() {
  const graph = WorkflowGraph(
    steps: [
      WorkflowStep(id: 's1', kind: 'ask', lane: 'a1', phase: 'p1'),
      WorkflowStep(
          id: 's2', kind: 'world-read', lane: 'workspace', phase: 'p1'),
    ],
    lanes: [WorkflowLane(id: 'a1'), WorkflowLane(id: 'a2')],
    participants: [
      WorkflowParticipant(
          id: 'c1', lane: 'a1', phase: 'p1', steps: ['s1'], many: true),
      WorkflowParticipant(
          id: 'c2', lane: 'workspace', phase: 'p1', steps: ['s2']),
    ],
    handoffs: [WorkflowHandoff(from: 'c1', to: 'c2')],
    phases: [WorkflowPhase(id: 'p1', name: 'plan')],
    holes: [WorkflowDisplayHole(siteId: 'h1')],
  );
  return const Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      WorkflowPermissionBlock(
        request: WorkflowPermissionRequest(
          requestId: 'g1',
          kind: 'amendWorkflow',
          displayKind: 'create_workflow',
          causalityGraph: graph,
          input: {
            'name': 'content-pipeline',
            'run_id': 'nightly-run',
            'script': 'ask draft the outline\nrun publish',
            'predecessor': {'status': 'running', 'script_inherited': true},
            'adjustable_settings': {
              'subagent_model': true,
              'concurrency_ceiling': 13,
            },
            'saved': {
              'name': 'weekly-digest',
              'path': 'workflows/weekly.md',
              'scope': 'project',
              'args': {'topic': 'ai', 'count': 3},
            },
          },
        ),
      ),
      SizedBox(height: 16),
      WorkflowPermissionBlock(
        request: WorkflowPermissionRequest(
          requestId: 'g2',
          kind: 'fillWorkflowHole',
          input: {
            'run_id': 'run-9',
            'hole_id': 'h1',
            'hole': {'name': 'draft intro'},
            'script': 'fill h1 with the intro',
            'max_concurrency': 2,
            'subagent_model': 'openai/gpt-5',
          },
        ),
      ),
    ],
  );
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(
      WidgetTester t, Size sz, Brightness b, bool arabic, String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: arabic ? const Locale('ar') : const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme:
            b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: MediaQuery(
          data: MediaQueryData(size: sz),
          child: Scaffold(
            body: SingleChildScrollView(
              child: Padding(
                padding: const EdgeInsets.all(16),
                child: goldenSurface(),
              ),
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    // Open the first block's script layer for the frame.
    await t.tap(find.byKey(const Key('workflow-script-toggle')).first);
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(
        find.byKey(const Key('shot')),
        matchesGoldenFile(
            'goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    testWidgets('permission block dark $tag',
        (t) => shot(t, sz, Brightness.dark, false, 'workflow_perm_dark'));
    testWidgets('permission block light $tag',
        (t) => shot(t, sz, Brightness.light, false, 'workflow_perm_light'));
    testWidgets('permission block ar dark $tag',
        (t) => shot(t, sz, Brightness.dark, true, 'workflow_perm_ar_dark'));
  }
}
