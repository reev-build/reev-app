import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

final reg = ToolRendererRegistry();
const ctx = ToolContext(workspacePath: '/ws');
ToolContext arCtx() =>
    const ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar'));

ToolCallRow createRow({String status = 'success', Map<String, Object?>? display, Map<String, Object?>? input, String name = 'CreateWorkflow', String? outputText}) =>
    ToolCallRow.fromJson({
      'toolCallId': 'cw1',
      'toolName': name,
      'status': status,
      'input': input ??
          {
            'name': 'release-check',
            'script': 'export async function main() {\n\tconst out = await files.read("a.ts");\n\tif (out == null) {\n\t\treturn;\n\t}\n}\n',
          },
      'output': {'text': outputText ?? 'ok', if (display != null) 'display': display},
    });

void main() {
  setUpAll(loadTestFonts);

  test('compiled feedback: draft row with counts and flagged script lines', () {
    final spec = reg.build(
        createRow(
          status: 'success',
          display: {
            'kind': 'create_workflow',
            'ok': false,
            'errorCount': 3,
            'truncated': true,
            'diagnostics': [
              {'line': 3, 'column': 5, 'code': 2322, 'message': "Type 'null' is not assignable."},
              {'line': 3, 'column': 9, 'code': 9003, 'message': 'files.read needs a workspace root'},
            ],
          },
        ),
        ctx);
    expect(spec.kindLabel, 'Workflow draft');
    expect(spec.statusLabel, '3 to fix · not run');
    expect(spec.showFailureStatus, false);
    expect(spec.bodyKind, BodyKind.workflowCreate);
    final v = spec.bodyData.first as CreateWorkflowView;
    expect(v.compileErrors, true);
    expect(v.diagnostics!.flaggedLines, [3]);
    expect(isWorkflowAnalyzerRuleCode(9003), true);
    expect(isWorkflowAnalyzerRuleCode(2322), false);
  });

  test('compiled ok shows compiled status word', () {
    final spec = reg.build(
        createRow(display: {'kind': 'create_workflow', 'ok': true, 'diagnostics': []}),
        ctx);
    expect(spec.kindLabel, 'Workflow');
    expect(spec.statusLabel, 'compiled');
  });

  test('writing and validating phase words', () {
    expect(
        reg.build(createRow(status: 'inputStreaming'), ctx).kindLabel,
        'Writing workflow');
    expect(reg.build(createRow(status: 'running'), ctx).kindLabel,
        'Validating workflow');
  });

  test('amend: lineage line + script-unchanged note', () {
    final spec = reg.build(
        createRow(
            name: 'AmendWorkflow',
            input: {'run_id': 'run_9', 'max_concurrency': 4, 'name': 'x'},
            display: {'kind': 'create_workflow', 'ok': true, 'diagnostics': []}),
        ctx);
    expect(spec.kindLabel, 'Workflow amendment');
    final v = spec.bodyData.first as CreateWorkflowView;
    expect(v.amendTarget, 'run_9');
  });

  test('retune: settled concurrency-only amend is a settings row', () {
    final spec = reg.build(
        createRow(name: 'AmendWorkflow', input: {'run_id': 'run_9', 'max_concurrency': 3}),
        ctx);
    expect(spec.kindLabel, 'Settings changed');
    expect(spec.primaryText, 'at most 3 at once');
    final back = reg.build(
        createRow(name: 'AmendWorkflow', input: {'run_id': 'run_9', 'max_concurrency': null}),
        ctx);
    expect(back.primaryText, 'limit back to the default');
  });

  test('hole row: name prefixed and hole vocabulary', () {
    final spec = reg.build(
        createRow(name: 'FillWorkflowHole', input: {'name': 'research-gap'}),
        ctx);
    expect(spec.primaryText, '· research-gap');
    expect(spec.kindLabel, 'Hole fill');
  });

  test('no script note', () {
    final spec = reg.build(createRow(input: {'name': 'x'}, outputText: ''), ctx);
    final v = spec.bodyData.first as CreateWorkflowView;
    expect(v.noScript, true);
  });

  testWidgets('create workflow golden en/ar', (t) async {
    for (final ar in [false, true]) {
      await t.binding.setSurfaceSize(const Size(390, 420));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final spec = reg.build(
          createRow(
            display: {
              'kind': 'create_workflow',
              'ok': false,
              'errorCount': 2,
              'diagnostics': [
                {'line': 3, 'column': 5, 'code': 2322, 'message': "Type 'null' is not assignable to type 'String'."},
                {'line': 4, 'column': 3, 'code': 9003, 'message': 'files.read needs a workspace root'},
              ],
            },
          ),
          ar ? arCtx() : ctx);
      await t.pumpWidget(MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiDark(),
          home: Directionality(
              textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
              child: Scaffold(
                  body: Padding(
                      padding: const EdgeInsets.all(12),
                      child: SingleChildScrollView(
                          child: ToolCardBody(spec: spec)))))));
      await expectLater(find.byType(Scaffold),
          matchesGoldenFile('goldens/workflow_create_390_${ar ? 'ar' : 'en'}.png'));
    }
  });

  // ---- eval-workflow-snippet ----
  test('snippet: success unwraps the return value', () {
    final response =
        'The snippet completed in 42ms.\nReturn value:\n{"a": 1}\n\nLogs:\n- first\n- second';
    final spec = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 's1',
          'toolName': 'EvalWorkflowSnippet',
          'status': 'success',
          'input': {'code': 'return {a: 1};'},
          'output': {
            'text': response,
            'display': {
              'kind': 'eval_workflow_snippet',
              'ok': true,
              'durationMs': 42,
              'response': response,
              'logs': ['first', 'second'],
              'diagnostics': [],
            },
          },
        }),
        ctx);
    expect(spec.kindLabel, 'Workflow snippet');
    expect(spec.primaryText, '42ms');
    final v = spec.bodyData.first as SnippetView;
    expect(v.response, '{"a": 1}');
    expect(snippetValue(v.response!).$2, 'json');
  });

  test('snippet: failed shows Failed word and keeps diagnostics', () {
    final spec = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 's2',
          'toolName': 'EvalWorkflowSnippet',
          'status': 'success',
          'input': {'code': 'boom('},
          'output': {
            'text': 'The snippet has errors:\nL1:C5 broken\n\nNOTE: The snippet was NOT executed — fix the errors above and call the tool again.',
            'display': {
              'kind': 'eval_workflow_snippet',
              'ok': false,
              'response': 'The snippet has errors:\nL1:C5 broken\n\nNOTE: The snippet was NOT executed — fix the errors above and call the tool again.',
              'logs': <String>[],
              'diagnostics': [
                {'line': 1, 'column': 5, 'code': 1005, 'message': 'broken'}
              ],
            },
          },
        }),
        ctx);
    expect(spec.showFailureStatus, true);
    final v = spec.bodyData.first as SnippetView;
    expect(v.diagnostics, isNotNull);
    expect(v.response, isNull); // pure diagnostics note unwraps to nothing
  });

  // ---- resolve-workflow-question ----
  test('resolve question: inline preview clipped, failed keeps outcome', () {
    final long = 'word ' * 60;
    final spec = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 'q1',
          'toolName': 'ResolveWorkflowQuestion',
          'status': 'success',
          'input': {'question_id': 'q-77', 'answer': long},
          'output': {'text': 'Answer recorded.'},
        }),
        ctx);
    expect(spec.kindLabel, 'Answered question');
    expect(spec.primaryText.length, 161);
    final failed = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 'q2',
          'toolName': 'ResolveWorkflowQuestion',
          'status': 'error',
          'input': {'question_id': 'q-77', 'answer': 'yes'},
          'error': {'message': 'unknown question id'},
        }),
        ctx);
    expect(failed.showFailureStatus, true);
    final v = failed.bodyData.first as ResolveQuestionView;
    expect(v.outcome, 'unknown question id');
  });

  testWidgets('resolve question golden en/ar', (t) async {
    for (final ar in [false, true]) {
      await t.binding.setSurfaceSize(const Size(390, 360));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final spec = reg.build(
          ToolCallRow.fromJson({
            'toolCallId': 'q1',
            'toolName': 'ResolveWorkflowQuestion',
            'status': 'success',
            'input': {'question_id': 'q-77', 'answer': 'Ship it as is; the risk is covered by the existing feature flag.'},
            'output': {'text': 'Answer recorded.'},
          }),
          ar ? arCtx() : ctx);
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
          matchesGoldenFile('goldens/resolve_question_390_${ar ? 'ar' : 'en'}.png'));
    }
  });

  // ---- list-saved-workflows ----
  test('list saved workflows: entries, args, invalid box', () {
    final spec = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 'l1',
          'toolName': 'ListSavedWorkflows',
          'status': 'success',
          'input': {},
          'output': {
            'text': 'x',
            'display': {
              'kind': 'saved_workflow_list',
              'workflows': [
                {'name': 'release-check', 'description': 'Full release gate', 'scope': 'global', 'path': '~/.reev/workflows/release-check.js', 'args': {'target': {}, 'fast': {}}},
                {'name': 'lint-sweep', 'scope': 'project'},
              ],
              'invalid': [
                {'path': '.reev/workflows/broken.js', 'reason': 'frontmatter missing'}
              ],
            },
          },
        }),
        ctx);
    expect(spec.kindLabel, 'Saved workflows');
    expect(spec.primaryText, '2 workflows');
    final v = spec.bodyData.first as SavedWorkflowListView;
    expect(v.workflows.first.argNames, ['target', 'fast']);
    expect(v.invalid.single.$1, '.reev/workflows/broken.js');
    expect(
        reg.build(
            ToolCallRow.fromJson({
              'toolCallId': 'l2',
              'toolName': 'ListSavedWorkflows',
              'status': 'success',
              'input': {},
              'output': {
                'text': 'x',
                'display': {'kind': 'saved_workflow_list', 'workflows': []}
              },
            }),
            ctx).primaryText,
        'No saved workflows in this project');
  });

  testWidgets('list saved workflows golden en/ar', (t) async {
    for (final ar in [false, true]) {
      await t.binding.setSurfaceSize(const Size(390, 320));
      addTearDown(() => t.binding.setSurfaceSize(null));
      final spec = reg.build(
          ToolCallRow.fromJson({
            'toolCallId': 'l1',
            'toolName': 'ListSavedWorkflows',
            'status': 'success',
            'input': {},
            'output': {
              'text': 'x',
              'display': {
                'kind': 'saved_workflow_list',
                'workflows': [
                  {'name': 'release-check', 'description': 'Full release gate: analyze, test, build', 'scope': 'global', 'args': {'target': {}}},
                  {'name': 'lint-sweep', 'scope': 'project'},
                ],
                'invalid': [
                  {'path': '.reev/workflows/broken.js', 'reason': 'frontmatter missing'}
                ],
              },
            },
          }),
          ar ? arCtx() : ctx);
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
          matchesGoldenFile('goldens/saved_workflows_390_${ar ? 'ar' : 'en'}.png'));
    }
  });
}
