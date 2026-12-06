// Row 20 of the case table as a picture: a restored interrupted turn, its
// group open because the turn did not end clean, and the call that was still
// running when the session stopped reading Stopped instead of spinning.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('restored interrupted turn with a stopped call', (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const TimelineView(rows: [
      UserInputRow('u1', text: 'refactor the settings page'),
      WorkedForRow('w1', seconds: 12, end: WorkedTurnEnd.interrupted, items: [
        ToolCallRow('t1', toolName: 'Read',
            payload: {'input': '{"path":"lib/settings.dart"}', 'status': 'success'}),
        ToolCallRow('t2', toolName: 'Bash', payload: {
          'input': '{"command":"flutter test test/settings_test.dart"}',
          'status': 'cancelled',
        }),
      ]),
    ])));
    await t.pump(const Duration(milliseconds: 400));
    await expectLater(
      find.byType(Scaffold),
      matchesGoldenFile('goldens/restored_turn_stopped_dark_360x800.png'),
    );
  });
}
