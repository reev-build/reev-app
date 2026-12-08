import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// The todo steps sit on their own rounded surface inside the card
/// (`space-y-1 rounded-xl bg-surface px-3 py-2` on the reference's
/// ToolCallBlocks/renderers/todo.tsx), not on the card background (report row
/// 80).
///
/// This test asserts the panel's structure only. It used to also write a
/// screenshot to `/downloads/row80-todo-panel.png` for a human to look at,
/// which made the test pass or fail on whether one machine's home directory
/// existed. A picture for a person to read belongs in the report, not in a
/// test's assertions, so it is gone.
void main() {
  testWidgets('the steps sit on a rounded surface panel', (t) async {
    t.view.physicalSize = const Size(390, 400);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    late ToolCardColors colors;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        backgroundColor: const Color(0xFF101010),
        body: Builder(builder: (ctx) {
          colors = ToolCardTheme.of(ctx);
          return const Padding(
            padding: EdgeInsets.all(16),
            child: TodoList(items: [
              {'content': 'Read the report', 'status': 'completed'},
              {'content': 'Cut the patch', 'status': 'in_progress'},
              {'content': 'Send it', 'status': 'pending'},
            ]),
          );
        }),
      ),
    ));

    final panels = t
        .widgetList<Container>(find.byType(Container))
        .where((c) =>
            c.decoration is BoxDecoration &&
            (c.decoration! as BoxDecoration).color == colors.surface)
        .toList();
    expect(panels, hasLength(1), reason: 'no container paints the surface');
    final d = panels.single.decoration! as BoxDecoration;
    expect(d.borderRadius, BorderRadius.circular(12));
    expect(panels.single.padding,
        const EdgeInsets.symmetric(horizontal: 12, vertical: 8));
  });
}
