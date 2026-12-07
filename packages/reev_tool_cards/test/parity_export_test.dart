// Exports parity goldens named like the original capture (DPR 1, 1440x900, dark, ltr).
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/tmp/ws');
  final rows = [
    ToolCallRow(
        toolCallId: 'b',
        toolName: 'Bash',
        status: ToolRowStatus.success,
        input: {'command': 'ls -la && cat README.md'},
        display: const BashDisplay(stdout: '', stderr: '', exitCode: 1),
        outputText:
            'total 52\ndrwxr-x---  6 sandbox sandbox 4096 Dec  1 16:08 .\ndrwxr-x--- 22 sandbox sandbox 4096 Dec  1 13:21 ..\n-rw-r-----  1 sandbox sandbox 2656 Dec  1 13:21 build-remote.ts\n-rw-r-----  1 sandbox sandbox  837 Dec  1 13:21 buildRemoteValidation.ts\ndrwxr-xr-x  2 sandbox sandbox 4096 Dec  1 16:08 dist\ncat: README.md: No such file or directory'),
    ToolCallRow(
        toolCallId: 'r',
        toolName: 'Read',
        status: ToolRowStatus.success,
        input: {'file_path': '/tmp/ws/demo/app.py'}),
  ];
  Future<void> shot(WidgetTester t, String name, List<String> taps) async {
    await t.binding.setSurfaceSize(const Size(1440, 900));
    t.view.devicePixelRatio = 1;
    addTearDown(() => t.binding.setSurfaceSize(null));
    await t.pumpWidget(RepaintBoundary(
        key: const ValueKey('p'),
        child: MaterialApp(
            debugShowCheckedModeBanner: false,
            theme: ReevTheme.zaiDark(),
            home: Scaffold(
                body: Center(
                    child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 896),
                        child: Padding(
                            padding: const EdgeInsets.fromLTRB(24, 80, 24, 0),
                            child: Align(
                                alignment: Alignment.topLeft,
                                child: ToolRowList(
                                    rows: rows,
                                    registry: reg,
                                    ctx: ctx,
                                    settings: const GroupSettings(execute: false),
                                    turn: const TurnInfo(TurnState.worked,
                                        duration: Duration(seconds: 2),
                                        defaultOpen: true))))))))));
    for (final x in taps) {
      await t.tap(find.text(x).first);
      await t.pumpAndSettle();
    }
    await expectLater(find.byKey(const ValueKey('p')),
        matchesGoldenFile('goldens/parity/$name'));
  }

  testWidgets('tools-group-expanded', (t) async {
    await shot(t, 'tools-group-expanded__dark__ltr__1.0__1440x900.png', []);
  });
  testWidgets('tools-rows-expanded', (t) async {
    // Rows that bear a body are expanded by default now, so this capture is
    // the default state; the taps that used to expand them would close them.
    await shot(t, 'tools-rows-expanded__dark__ltr__1.0__1440x900.png', []);
  });
}
