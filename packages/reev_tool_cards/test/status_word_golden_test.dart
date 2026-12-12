import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_test_support/testing.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

/// The most a status-card master may differ from its render, as a fraction of
/// the image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is
/// 0.01%, about 159 of this frame's 1587600 px at 1260x1260; the framework
/// default of 0.01 would be 15876 of them).
///
/// The status word is the whole point of the card: "Failed" against
/// "Retrieved" is the difference between a person re-running a command and a
/// person ignoring a broken one, and the session pane lane measured one of these
/// words moving 67 points at normal text size - a shift the framework default of
/// 0.01 would have accepted.
const double statusWordGoldenTolerance = 0.0001;

void main() {
  setUpAll(() {
    loadTestFonts();
    useBoundedGolden('test/status_word_golden_test.dart',
        tolerance: statusWordGoldenTolerance);
  });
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
