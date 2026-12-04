import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: SingleChildScrollView(child: child)),
    );

/// d209: the turn group's body is chronological. A reasoning block that ran
/// between two tool calls sits between them, not hoisted above the turn
/// (reference ConversationTurnGroup.tsx:788 renders `segment.flowItems` in
/// order).
void main() {
  testWidgets('reasoning stays between the tool calls it ran between',
      (t) async {
    final row = WorkedForRow('w1',
      running: true,
      seconds: 3,
      items: [
        ToolCallRow('c1', toolName: 'Bash', payload: {'command': 'ls'}),
        ReasoningRow('r1', text: 'checking the output', durationMs: 1000),
        ToolCallRow('c2', toolName: 'Read', payload: {'path': 'a.dart'}),
      ],
    );
    await t.pumpWidget(app(RowView(row)));
    await t.pump();
    final bash = t.getTopLeft(find.textContaining('Terminal')).dy;
    final thought = t.getTopLeft(find.text('Thought')).dy;
    final read = t.getTopLeft(find.textContaining('Read')).dy;
    expect(bash, lessThan(thought),
        reason: 'the first tool call ran before the reasoning');
    expect(thought, lessThan(read),
        reason: 'the second tool call ran after the reasoning');
  });

  testWidgets('two tool calls with no reasoning in between stay in order',
      (t) async {
    final row = WorkedForRow('w1',
      running: true,
      seconds: 3,
      items: [
        ToolCallRow('c1', toolName: 'Bash', payload: {'command': 'ls'}),
        ToolCallRow('c2', toolName: 'Read', payload: {'path': 'a.dart'}),
      ],
    );
    await t.pumpWidget(app(RowView(row)));
    await t.pump();
    expect(t.getTopLeft(find.textContaining('Terminal')).dy,
        lessThan(t.getTopLeft(find.textContaining('Read')).dy));
  });
}
