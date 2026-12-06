import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'package:reev_design/reev_design.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

ToolCallRow row(String name, Map<String, Object?> input, String status, {String? out, String? err}) =>
    ToolCallRow.fromJson({
      'toolCallId': name,
      'toolName': name,
      'status': status,
      'input': input,
      if (out != null) 'output': {'text': out},
      if (err != null) 'error': {'message': err},
    });

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  for (final ar in [false, true]) {
    for (final w in [390.0, 412.0, 430.0]) {
      testWidgets('sections ${ar ? 'ar' : 'en'} $w', (t) async {
        t.view.physicalSize = Size(w, 1500);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en'));
        final rows = [
          row('submit_result', {'result': '{"summary":"done","files":3}'}, 'success'),
          row('submit_result', {'result': 'All tasks complete.'}, 'error', err: 'Schema mismatch'),
          row('resolve_workflow_question', {'question_id': 'q-42', 'answer': 'Use the staging bucket.'}, 'success', out: 'Delivered'),
          row('escalate', {'question': 'Which branch?', 'context': 'Two candidates'}, 'success', out: 'main'),
          ToolCallRow.fromJson({
            'toolCallId': 'w1', 'toolName': 'CreateWorkflow', 'status': 'success',
            'input': {'name': 'deploy', 'script': 'const a = 1;\nawait foo(a);\nreturn a;'},
            'output': {'text': '', 'display': {'kind': 'create_workflow', 'ok': false, 'errorCount': 2, 'diagnostics': [
              {'line': 2, 'column': 7, 'code': 2304, 'message': 'Cannot find name foo.'},
              {'line': 3, 'column': 1, 'code': 9003, 'message': 'Top-level return is not allowed.'}]}},
          }),
          ToolCallRow.fromJson({
            'toolCallId': 'w2', 'toolName': 'FillWorkflowHole', 'status': 'success',
            'input': {'run_id': 'r1', 'hole_id': 'h1', 'script': 'await agent("x");'},
            'output': {'text': 'ok', 'display': {'kind': 'create_workflow', 'ok': true, 'fill': {'siteId': 'h1', 'name': 'collect data'}}},
          }),
        ];
        await t.pumpWidget(MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: Directionality(
            textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
            child: Scaffold(
                body: SingleChildScrollView(
                    child: Column(children: [
              for (final r in rows)
                ToolCard(l10n: stringsFor('en'), id: '${rows.indexOf(r)}', spec: reg.build(r, ctx)),
            ]))),
          ),
        ));
        await t.pumpAndSettle();
        for (var k = 0; k < rows.length; k++) {
          await t.tap(find.byType(ToolCard).at(k));
          await t.pumpAndSettle();
        }
        expect(t.takeException(), isNull);
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/sections_${ar ? 'ar' : 'en'}_${w.toInt()}.png'));
      });
    }
  }
}
