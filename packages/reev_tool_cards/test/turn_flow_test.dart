import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

ToolCallRow r(String id, String tool, String status, Map<String, Object?> input,
        {Map<String, Object?>? extra}) =>
    ToolCallRow.fromJson(
        {'toolCallId': id, 'toolName': tool, 'status': status, 'input': input, ...?extra});

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  List<ToolCallRow> rows(bool running) => [
        r('1', 'Read', 'success', {'file_path': '/ws/lib/main.dart'}),
        r('2', 'Grep', 'success', {'pattern': 'foo'}),
        r('3', 'Edit', 'success', {'file_path': '/ws/lib/app.dart', 'old_string': 'a', 'new_string': 'b'}),
        r('4', 'Bash', 'success', {'command': 'flutter test'}, extra: {'output': {'text': 'ok'}}),
        r('5', 'Write', running ? 'running' : 'success', {'file_path': '/ws/README.md', 'content': 'x'}),
      ];
  for (final ar in [false, true]) {
    final l = ar ? 'ar' : 'en';
    Widget host(Widget c) => MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ReevTheme.zaiDark(),
        home: Directionality(
            textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
            // The host scrolls; ToolRowList is a Column. The surface stays a
            // real 390x330 phone, so a row that cannot fit is still reported.
            child: Scaffold(
                body: SingleChildScrollView(
                    padding: const EdgeInsets.all(16), child: c))));
    final ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings(l));
    testWidgets('turn flow $l', (t) async {
      await t.binding.setSurfaceSize(const Size(390, 330));
      addTearDown(() => t.binding.setSurfaceSize(null));
      for (final step in ['running', 'finished', 'finished_open']) {
        final running = step == 'running';
        await t.pumpWidget(host(Align(
            alignment: Alignment.topCenter,
            child: ToolRowList(
                key: ValueKey(step),
                rows: rows(running),
                registry: reg,
                ctx: ctx,
                segmentRunning: running,
                turn: TurnInfo(running ? TurnState.working : TurnState.worked,
                    duration: const Duration(seconds: 42), defaultOpen: running || step == 'finished_open')))));
        await t.pump(const Duration(milliseconds: 300));
        await expectLater(find.byType(Scaffold), matchesGoldenFile('goldens/flow_${step}_390_$l.png'));
      }
    });
  }
}
