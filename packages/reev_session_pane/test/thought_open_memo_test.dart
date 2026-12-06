// A thought the reader opened stays open after the lazy list disposed its row.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/thought_row.dart';

Widget _app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: child),
    );

void main() {
  testWidgets('an opened thought is still open after it was scrolled away',
      (t) async {
    t.view.physicalSize = const Size(360, 600);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    final rows = <ConversationRow>[
      const UserInputRow('u0', text: 'go'),
      const ReasoningRow('r1',
          text: 'FIRST-LINE-MARKER\nlast line of thinking', durationMs: 3000),
      for (var i = 0; i < 40; i++)
        AssistantTextRow('a$i', markdown: 'filler line number $i ' * 8),
    ];
    await t.pumpWidget(_app(TimelineView(rows: rows)));
    await t.pump(const Duration(milliseconds: 400));
    final pos = t.state<ScrollableState>(find.byType(Scrollable).first).position;
    pos.jumpTo(pos.maxScrollExtent);
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('FIRST-LINE-MARKER'), findsNothing);
    await t.tap(find.textContaining('Thought'));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.textContaining('FIRST-LINE-MARKER'), findsOneWidget);

    pos.jumpTo(0);
    await t.pump(const Duration(milliseconds: 400));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.textContaining('Thought'), findsNothing,
        reason: 'the row was disposed, which is what loses state');
    pos.jumpTo(pos.maxScrollExtent);
    await t.pump(const Duration(milliseconds: 600));
    expect(find.textContaining('FIRST-LINE-MARKER'), findsOneWidget,
        reason: 'still open');
  });
}
