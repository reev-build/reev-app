import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input) =>
    ToolCallRow.fromJson({'toolCallId': id, 'toolName': tool, 'status': status, 'input': input});

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  final rows = [
    r('1', 'Read', 'success', {'file_path': '/ws/a.ts'}),
    r('2', 'Grep', 'success', {'pattern': 'x'}),
    r('3', 'Bash', 'success', {'command': 'ls'}),
    r('4', 'Edit', 'success', {'file_path': '/ws/a.ts', 'old_string': 'a', 'new_string': 'b'}),
    r('5', 'WebFetch', 'running', {'url': 'https://example.com'}),
  ];
  for (final running in [true, false])
    testWidgets('one reply = exactly one work group (${running ? 'running' : 'done'})', (t) async {
      await t.pumpWidget(MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiDark(),
          home: Scaffold(
              body: SingleChildScrollView(
                  child: ToolRowList(
                      rows: rows,
                      registry: reg,
                      ctx: ctx,
                      segmentRunning: running,
                      turn: TurnInfo(running ? TurnState.working : TurnState.worked,
                          duration: const Duration(seconds: 30)))))));
      await t.pump(const Duration(milliseconds: 300));
      expect(find.byType(TurnGroupHeader), findsOneWidget);
      expect(find.byType(ReevWorkingLine), findsOneWidget);
      expect(find.byType(ReevWorkBar), running ? findsOneWidget : findsNothing);
      // collapsed: none of the 5 tools' rows are built outside the group
      expect(find.byType(ToolCard), findsNothing);
      await t.tap(find.byType(ReevWorkingLine));
      await t.pump(const Duration(milliseconds: 400));
      expect(find.byType(ReevWorkingLine), findsOneWidget);
      expect(find.byType(ReevWorkBar), findsNothing);
      expect(find.byType(ToolCard), findsWidgets); // everything lives inside the group
    });
}
