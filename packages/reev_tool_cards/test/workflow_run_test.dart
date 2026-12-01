import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

final display = <String, Object?>{
  'kind': 'get_workflow_run',
  'status': 'running',
  'label': 'Release check',
  'summary': 'On phase 2 of 3, 5 steps settled, 2 running',
  'generatedAt': 1000000,
  'usage': {'spentTokens': 12400, 'nodesCompleted': 5, 'nodesFailed': 0, 'nodesObserved': 7, 'nodesRunning': 2},
  'phases': [
    {'name': 'Plan', 'state': 'done', 'rounds': 1, 'nodesSettled': 2, 'nodesRunning': 0, 'enteredAt': 900000, 'exitedAt': 940000},
    {'name': 'Build', 'state': 'current', 'rounds': 2, 'nodesSettled': 3, 'nodesRunning': 2, 'enteredAt': 940000},
    {'name': 'Ship', 'state': 'ahead'},
  ],
  'subagents': [
    {'name': 'builder', 'siteId': 'build', 'ordinal': 1, 'state': 'executing', 'phaseName': 'Build', 'tokens': 8200, 'startedAt': 985000, 'turn': 3, 'toolCalls': 4, 'lastTool': {'name': 'Bash', 'target': 'flutter test', 'at': 996000}, 'stepsSettled': 1, 'stepsFailed': 0},
    {'siteId': 'qa', 'ordinal': 0, 'state': 'waiting', 'waitCause': 'slot', 'waitSince': 970000, 'retryAfterMs': 12000, 'tokens': 0, 'stepsSettled': 0, 'stepsFailed': 0},
  ],
  'health': {'lastProgressAt': 996000, 'concurrency': {'effective': 2, 'cap': 4}, 'consecutiveFailures': 0, 'cachedSteps': 1},
  'logTail': [{'at': 990000, 'message': 'build started'}],
};

void main() {
  listTests();
  saveTests();
  setUpAll(loadTestFonts);
  test('formatting matches original', () {
    expect(formatWorkflowDuration(40000), '40s');
    expect(formatWorkflowDuration(310000), '5m 10s');
    expect(formatWorkflowDuration(8100000), '2h 15m');
    expect(formatWorkflowDuration(180000000), '2d 2h');
    expect(formatWorkflowTokenCount(12400), '12.4k');
    expect(formatWorkflowAge(null, 5), isNull);
    expect(WorkflowRunView.tryParse({'kind': 'other'}), isNull);
  });

  test('roster activity cells', () {
    final v = WorkflowRunView.tryParse(display)!;
    const l = WorkflowStrings('en');
    expect(subagentActivity(v.subagents![0], v.generatedAt, l), [
      '15s on this step', 'turn 3', '4 tool calls', 'last Bash flutter test 4s ago'
    ]);
    expect(subagentActivity(v.subagents![1], v.generatedAt, l),
        ['waiting for a slot', 'for 30s', 'retry in 12s']);
  });

  for (final ar in [false, true])
  for (final gw in [390.0, 412.0, 430.0]) {
    testWidgets('golden ${ar ? 'ar' : 'en'} $gw', (t) async {
      await t.binding.setSurfaceSize(Size(gw, 660));
      addTearDown(() => t.binding.setSurfaceSize(null));
      await t.pumpWidget(MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiDark(),
          home: Directionality(
              textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
              child: Scaffold(
                  body: Padding(
                      padding: const EdgeInsets.all(12),
                      child: SingleChildScrollView(
                          child: WorkflowRunBody(
                              run: WorkflowRunView.tryParse(ar ? {...display, 'summary': 'في المرحلة 2 من 3، 5 خطوات منتهية، 2 قيد التشغيل'} : display)!,
                              l: WorkflowStrings(ar ? 'ar' : 'en'))))))));
      await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/workflow_run_${gw.toInt()}_${ar ? 'ar' : 'en'}.png'));
    });
  }
}

void listTests() {
  testWidgets('list runs spec + body', (t) async {
    final reg = ToolRendererRegistry();
    const ctx = ToolContext(workspacePath: '/ws');
    final row = ToolCallRow.fromJson({
      'toolCallId': 'l1',
      'toolName': 'ListWorkflowRuns',
      'status': 'success',
      'input': {},
      'output': {
        'text': 'x',
        'display': {
          'kind': 'list_workflow_runs',
          'truncated': true,
          'runs': [
            {'runId': 'r1', 'label': 'release-check', 'status': 'running', 'ownedByThisSession': true, 'updatedAt': 1700000000000, 'spentTokens': 2300},
            {'runId': 'r2', 'label': 'lint-sweep', 'status': 'stopped', 'stopReason': 'user', 'possiblyInterrupted': true, 'updatedAt': 1700000100000, 'spentTokens': 90},
          ]
        }
      }
    });
    final spec = reg.build(row, ctx);
    expect(spec.kindLabel, 'Workflow runs');
    expect(spec.primaryText, '2 runs');
    expect(spec.bodyKind, BodyKind.workflowRuns);
    await t.binding.setSurfaceSize(const Size(390, 260));
    addTearDown(() => t.binding.setSurfaceSize(null));
    await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
            body: Padding(
                padding: const EdgeInsets.all(12),
                child: ToolCardBody(spec: spec)))));
    expect(find.text('release-check'), findsOneWidget);
    expect(find.text('this session'), findsOneWidget);
    expect(find.text('possibly interrupted'), findsOneWidget);
    expect(find.text('by you'), findsOneWidget);
    expect(find.text('2.3k'), findsOneWidget);
    await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/workflow_list_en.png'));
  });

  test('resume spec', () {
    final reg = ToolRendererRegistry();
    final row = ToolCallRow.fromJson({
      'toolCallId': 'r1',
      'toolName': 'ResumeWorkflowRun',
      'status': 'success',
      'input': {},
      'output': {'text': 'ok', 'display': {'kind': 'resume_workflow_run', 'runId': 'run_42'}}
    });
    final s = reg.build(row, const ToolContext(workspacePath: '/ws'));
    expect(s.kindLabel, 'Workflow run resumed');
    expect(s.primaryText, 'run_42');
    expect(s.secondaryText, 'Running in background');
  });
}

void saveTests() {
  ToolCallRow saveRow({bool ar = false}) => ToolCallRow.fromJson({
        'toolCallId': 'sv1',
        'toolName': 'SaveWorkflow',
        'status': 'success',
        'input': {
          'name': 'release-check',
          'description': 'Full release gate: analyze, test, build',
          'scope': 'global',
          'shadowing': 'hides_global',
          'overwrite': true,
          'path': '~/.reev/workflows/release-check.js',
          'whenToUse': 'Run before tagging a release',
        },
        'output': {'text': 'ok'},
      });

  test('save-workflow spec', () {
    final reg = ToolRendererRegistry();
    const ctx = ToolContext(workspacePath: '/ws');
    final spec = reg.build(saveRow(), ctx);
    expect(spec.kindLabel, 'Saved workflow');
    expect(spec.primaryText, 'release-check');
    expect(spec.kindDetail, 'overwrite · Global');
    expect(spec.bodyKind, BodyKind.keyValue);
    final rows = spec.bodyData.cast<List<String>>();
    expect(rows.length, 5);
    expect(rows[0][1], contains('release gate'));
    expect(rows[4], ['When to use', 'Run before tagging a release']);
    final running = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 'sv2',
          'toolName': 'SaveWorkflow',
          'status': 'running',
          'input': {'name': 'release-check', 'scope': 'project'},
        }),
        ctx);
    expect(running.kindLabel, 'Saving workflow');
    expect(running.kindDetail, isNull);
  });

  for (final ar in [false, true])
    testWidgets('save golden ${ar ? 'ar' : 'en'}', (t) async {
      final reg = ToolRendererRegistry();
      final spec = reg.build(saveRow(ar: ar), ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en')));
      await t.binding.setSurfaceSize(const Size(390, 260));
      addTearDown(() => t.binding.setSurfaceSize(null));
      await t.pumpWidget(MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiDark(),
          home: Directionality(
              textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
              child: Scaffold(
                  body: Padding(
                      padding: const EdgeInsets.all(12),
                      child: ToolCardBody(spec: spec))))));
      await expectLater(find.byType(Scaffold),
          matchesGoldenFile('goldens/workflow_save_390_${ar ? 'ar' : 'en'}.png'));
    });
}
