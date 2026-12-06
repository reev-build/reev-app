// A tool row the wire reports as cancelled renders as Stopped, not as a
// success: the settle pass rewrites a finished turn's stale running rows to
// cancelled, and the card must show it. Before this, adaptToolRow mapped
// every non-running non-error row to success, so a stopped call wore a
// green check.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/row_view.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

void main() {
  test('adaptToolRow maps the wire cancelled status to the card status', () {
    const row = ToolCallRow('t1', toolName: 'Bash', payload: {
      'input': '{"command":"ls"}',
      'status': 'cancelled',
    });
    expect(adaptToolRow(row).status, tc.ToolRowStatus.cancelled);
    // A real error still reads as an error, a real success as a success.
    const err = ToolCallRow('t2', toolName: 'Bash', payload: {
      'status': 'error',
      'error': 'boom',
    });
    expect(adaptToolRow(err).status, tc.ToolRowStatus.error);
    const ok = ToolCallRow('t3', toolName: 'Bash', payload: {
      'status': 'success',
    });
    expect(adaptToolRow(ok).status, tc.ToolRowStatus.success);
  });

  testWidgets('a restored interrupted turn shows its stopped call as stopped',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TimelineView(rows: const [
      UserInputRow('u1', text: 'go'),
      WorkedForRow('w1', seconds: 0, end: WorkedTurnEnd.interrupted, items: [
        ToolCallRow('t1', toolName: 'Bash', payload: {
          'input': '{"command":"flutter test"}',
          'status': 'cancelled',
        }),
      ]),
    ])));
    await t.pump(const Duration(milliseconds: 400));
    // The group opens (interrupted turns do) and the header says Stopped.
    expect(find.text('Stopped'), findsWidgets);
    // The card inside agrees: stopped, not a success check.
    final card = t.widget<tc.ToolCard>(find.byType(tc.ToolCard).first);
    expect(card.spec.status, tc.CardStatus.stopped,
        reason: 'a stopped call must not wear the success colour');
  });
}
