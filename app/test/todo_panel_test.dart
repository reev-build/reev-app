import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

/// The todo steps sit on their own rounded surface inside the card
/// (`space-y-1 rounded-xl bg-surface px-3 py-2`, todo.tsx:71), not on the card
/// background (report row 80).
void main() {
  testWidgets('the steps sit on a rounded surface panel', (t) async {
    t.view.physicalSize = const Size(390, 400);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final key = GlobalKey();
    late ToolCardColors colors;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        backgroundColor: const Color(0xFF101010),
        body: Builder(builder: (ctx) {
          colors = ToolCardTheme.of(ctx);
          return RepaintBoundary(
            key: key,
            child: const Padding(
              padding: EdgeInsets.all(16),
              child: TodoList(items: [
                {'content': 'Read the report', 'status': 'completed'},
                {'content': 'Cut the patch', 'status': 'in_progress'},
                {'content': 'Send it', 'status': 'pending'},
              ]),
            ),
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

    await t.runAsync(() async {
      final boundary =
          key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
      final image = await boundary.toImage(pixelRatio: 2);
      final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
      File('/downloads/row80-todo-panel.png')
          .writeAsBytesSync(bytes!.buffer.asUint8List());
    });
  });
}
