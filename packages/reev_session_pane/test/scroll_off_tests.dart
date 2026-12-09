// Shared scroll-stability test body: a work group that completes while it is
// below the viewport must not shift what the user is reading. This function
// lived inside turn_collapse_test.dart, so the three files that called it
// never compiled (undefined function) and their copy of the test never ran.
// Import it, do not copy it.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

void scrollOffTests() {
  testWidgets('group completing below the viewport does not shift what is read',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    SessionPaneState st(bool running) => SessionPaneState(
          title: 't',
          modelLabel: 'm',
          rows: [
            for (var i = 0; i < 30; i++)
              UserInputRow('u$i', text: 'older message number $i'),
            WorkedForRow('w1', seconds: 6, running: running, items: const [
              ToolCallRow('t1', toolName: 'Read', payload: {'path': 'a.dart'}),
              ToolCallRow('t2', toolName: 'Read', payload: {'path': 'b.dart'}),
              ToolCallRow('t3', toolName: 'Read', payload: {'path': 'c.dart'}),
            ]),
            const AssistantTextRow('a1',
                markdown: 'final answer', timeLabel: '01:00 PM'),
          ],
        );
    final c = FixtureController(st(true));
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
    ));
    await t.pump(const Duration(milliseconds: 400));
    // Scroll up (away from the bottom) so the group is below the viewport.
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, 900));
    await t.pump(const Duration(milliseconds: 400));
    final probe = find.textContaining('older message number').first;
    final before = t.getTopLeft(probe).dy;
    final label = (t.widget(probe) as Text).data;
    (c.state as ValueNotifier<SessionPaneState>).value = st(false);
    await t.pump(const Duration(milliseconds: 600));
    final again = find.text(label!);
    expect(again, findsOneWidget);
    expect(t.getTopLeft(again).dy, closeTo(before, 0.5),
        reason: 'visible row must not move when a group below completes');
  });
}
