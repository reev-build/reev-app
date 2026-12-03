import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/create_workflow_display.dart';
import 'package:reev_session_pane/src/widgets/workflow_result_card.dart';

/// Fixture payloads built on the shape the backend reports (the zod schema
/// in zcode's create-workflow-display.ts, mirrored by the share validator's
/// validate_create_workflow). Decoded from JSON so the parser sees the raw
/// wire map, not Dart literals.
final fullPayload = jsonDecode('''
{
  "kind": "create_workflow",
  "ok": false,
  "errorCount": 3,
  "diagnostics": [
    {"line": 7, "column": 9, "code": 9003,
     "message": "This ask may run in more than one lane; pin it with lane(\\"researcher\\") or the timeline cannot follow it."},
    {"line": 12, "column": 3, "code": 2304,
     "message": "Cannot find name 'briefs'."}
  ],
  "truncated": true,
  "causalityGraph": {
    "steps": [
      {"id": "s1", "kind": "ask", "label": "Draft the outline", "line": 3, "column": 5, "lane": "main", "phase": "p1"},
      {"id": "s2", "kind": "ask", "label": "Summarize the brief", "line": 7, "column": 9, "lane": "a1", "phase": "p1"},
      {"id": "s3", "kind": "world-read", "label": "files.read(\\"briefs/q3.md\\")", "line": 12, "column": 3, "lane": "workspace", "phase": "p2"},
      {"id": "s4", "kind": "ask", "label": "s4", "labelPattern": {"head": "Translate ", "tail": " into Arabic"}, "line": 7, "column": 9, "lane": "a2", "phase": "p2", "source": "s2"}
    ],
    "lanes": [
      {"id": "main"},
      {"id": "a1", "name": "researcher", "line": 6, "column": 7},
      {"id": "a2", "namePattern": {"head": "translator"}},
      {"id": "workspace"}
    ],
    "participants": [
      {"id": "c1", "phase": "p1", "lane": "a1", "steps": ["s2"]},
      {"id": "c2", "phase": "p2", "lane": "workspace", "steps": ["s3"]}
    ],
    "handoffs": [
      {"from": "c1", "to": "c2", "types": ["markdown"]}
    ],
    "phases": [
      {"id": "p1", "name": "plan", "line": 2, "column": 1},
      {"id": "p2", "name": "draft", "line": 11, "column": 1}
    ],
    "phaseEdges": [{"from": "p1", "to": "p2"}],
    "holes": [
      {"siteId": "h1", "name": "final review", "type": "string", "phase": "p2", "tail": true}
    ],
    "exits": ["p2"],
    "sink": ["p2"]
  }
}
''') as Object;

/// FillWorkflowHole row: fill block present, graph absent (the reference
/// "no site could be analysed" case), rendered as the honest empty state.
final fillEmptyPayload = jsonDecode('''
{
  "kind": "create_workflow",
  "ok": true,
  "errorCount": 0,
  "diagnostics": [],
  "fill": {"siteId": "h1", "name": "final review", "draftPath": "workflows/drafts/h1.md", "line": 41}
}
''') as Object;

/// No phase vocabulary: the card falls back to lane groups.
final laneGroupedPayload = jsonDecode('''
{
  "kind": "create_workflow",
  "ok": true,
  "errorCount": 0,
  "diagnostics": [],
  "causalityGraph": {
    "steps": [
      {"id": "s1", "kind": "ask", "label": "Check the calendar", "line": 2, "column": 3, "lane": "main"},
      {"id": "s2", "kind": "world-read", "label": "files.read(\\"agenda.md\\")", "line": 5, "column": 1, "lane": "a1"}
    ],
    "lanes": [
      {"id": "main"},
      {"id": "a1"}
    ],
    "participants": [],
    "handoffs": [],
    "truncated": true
  }
}
''') as Object;

Widget goldenSurface() {
  return Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      WorkflowResultCard(display: parseCreateWorkflowDisplay(fullPayload)),
      const SizedBox(height: 16),
      WorkflowResultCard(display: parseCreateWorkflowDisplay(fillEmptyPayload)),
      const SizedBox(height: 16),
      WorkflowResultCard(display: parseCreateWorkflowDisplay(laneGroupedPayload)),
    ],
  );
}

void main() {
  testWidgets('parser round-trips the fixture payload', (t) async {
    final d = parseCreateWorkflowDisplay(fullPayload)!;
    expect(d.ok, isFalse);
    expect(d.errorCount, 3);
    expect(d.diagnostics, hasLength(2));
    expect(d.truncated, isTrue);
    final g = d.graph!;
    expect(g.steps, hasLength(4));
    expect(g.steps[3].locationIsApproximate, isTrue);
    expect(g.steps[0].line, 3);
    expect(g.lanes[1].line, 6);
    expect(g.phases![0].name, 'plan');
    expect(g.holes!.single.name, 'final review');
    expect(g.sink, ['p2']);

    final empty = parseCreateWorkflowDisplay(fillEmptyPayload)!;
    expect(empty.ok, isTrue);
    expect(empty.graph, isNull);
    expect(empty.fill!.name, 'final review');

    expect(parseCreateWorkflowDisplay({'kind': 'other'}), isNull);
    expect(parseCreateWorkflowDisplay('nonsense'), isNull);
  });

  Future<void> shot(WidgetTester t, Brightness b, bool arabic, String name) async {
    const sz = Size(390, 844);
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
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: MediaQuery(
          data: const MediaQueryData(size: sz),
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
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/${name}_390x844.png'));
  }

  testWidgets('result card dark', (t) => shot(t, Brightness.dark, false, 'workflow_result_dark'));
  testWidgets('result card light', (t) => shot(t, Brightness.light, false, 'workflow_result_light'));
  testWidgets('result card ar dark', (t) => shot(t, Brightness.dark, true, 'workflow_result_ar_dark'));
}
