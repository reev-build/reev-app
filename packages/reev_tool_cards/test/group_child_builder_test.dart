import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show Material, MaterialApp;
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

const _edits = [
  ToolCallRow(toolCallId: 'e1', toolName: 'Edit', status: ToolRowStatus.success),
  ToolCallRow(toolCallId: 'e2', toolName: 'Edit', status: ToolRowStatus.success),
  ToolCallRow(toolCallId: 'e3', toolName: 'Edit', status: ToolRowStatus.success),
];

RowGroup _changesGroup() => groupRows(_edits,
        settings: const GroupSettings(changes: true))
    .whereType<RowGroup>()
    .single;

Widget _app(Widget child) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      home: Material(child: child),
    );

ToolContext _ctx() => ToolContext(l10n: ToolStrings('en'));

void main() {
  testWidgets('a host childBuilder supplies the group body', (t) async {
    final g = _changesGroup();
    await t.pumpWidget(_app(ToolGroupCard(
      group: g,
      registry: ToolRendererRegistry(),
      ctx: _ctx(),
      childBuilder: (c, rows) =>
          Text('HOSTCHILD-${rows.length}', textDirection: TextDirection.ltr),
    )));
    // A card starts closed, so the host's child body is one tap away.
    await t.pumpAndSettle();
    expect(find.text('HOSTCHILD-3'), findsNothing);
    // Only the group card itself: the package built no child cards.
    expect(find.byType(ToolCard), findsOneWidget);
    await t.tap(find.text('3 files'));
    await t.pumpAndSettle();
    expect(find.text('HOSTCHILD-3'), findsOneWidget);
    // The header closes it again.
    await t.tap(find.text('3 files'));
    await t.pumpAndSettle();
    expect(find.text('HOSTCHILD-3'), findsNothing);
  });

  testWidgets('no childBuilder keeps the package cards, unchanged', (t) async {
    final g = _changesGroup();
    await t.pumpWidget(_app(ToolGroupCard(
      group: g,
      registry: ToolRendererRegistry(),
      ctx: _ctx(),
    )));
    // Closed by default: the group card alone until the header is tapped.
    await t.pumpAndSettle();
    expect(find.text('HOSTCHILD-3'), findsNothing);
    expect(find.byType(ToolCard), findsOneWidget,
        reason: 'the closed group keeps only its own header');
    await t.tap(find.text('3 files'));
    await t.pumpAndSettle();
    expect(find.byType(ToolCard), findsNWidgets(4),
        reason: 'the group card plus its three children');
  });
}
