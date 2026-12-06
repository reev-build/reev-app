import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  testWidgets('render failure popup', (t) async {
    await t.binding.setSurfaceSize(const Size(420, 420));
    addTearDown(() => t.binding.setSurfaceSize(null));
    await t.pumpWidget(MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Padding(
          padding: const EdgeInsets.all(16),
          child:
              Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            ToolCard(l10n: stringsFor('en'), 
              id: 'run',
              spec: reg.build(
                  ToolCallRow.fromJson({
                    'toolCallId': 'run',
                    'toolName': 'Bash',
                    'status': 'running',
                    'input': {'command': 'flutter test --coverage'},
                  }),
                  ctx),
            ),
            ToolCard(l10n: stringsFor('en'), 
              id: 'fail',
              spec: reg.build(
                  ToolCallRow.fromJson({
                    'toolCallId': 'fail',
                    'toolName': 'Bash',
                    'status': 'error',
                    'input': {'command': 'flutter build apk'},
                    'error': {
                      'message':
                          'Target aot_android_asset_bundle failed: Exception: Gradle task assembleRelease failed with exit code 1'
                    },
                  }),
                  ctx),
            ),
            ToolCard(l10n: stringsFor('en'), 
              id: 'msg',
              spec: ToolCardSpec(
                kindLabel: 'Task output',
                primaryText: 'task-1',
                status: CardStatus.done,
                statusLabel: 'Retrieved',
                showStatusLabel: true,
              ),
            ),
          ]),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byType(MaterialApp),
        matchesGoldenFile('goldens/status_cards_closed.png'));
    await t.tap(find.text('Failed'));
    await t.pump(const Duration(milliseconds: 300));
    await expectLater(find.byType(MaterialApp),
        matchesGoldenFile('goldens/status_cards_popup.png'));
  });
}
