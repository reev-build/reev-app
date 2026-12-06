// A tool card's expanded state lives outside the widget (reference
// ToolLayout's module-level map keyed by toolId). The timeline only mounts a
// window of rows, so a card that scrolled away comes back - it must come back
// the way the user left it, not collapsed.
import 'dart:convert';
import 'dart:io';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'package:reev_design/reev_design.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

Map<String, ToolCallRow> load() {
  final m = jsonDecode(File('test/fixtures/rows.json').readAsStringSync())
      as Map<String, dynamic>;
  return m.map((k, v) =>
      MapEntry(k, ToolCallRow.fromJson((v as Map).cast<String, Object?>())));
}

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
          body: SizedBox(width: 360, child: SingleChildScrollView(child: child))),
    );

void main() {
  setUpAll(loadTestFonts);
  final rows = load();
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  testWidgets('an expanded card stays expanded across a remount', (t) async {
    final store = OpenStateStore();
    final spec = reg.build(rows['bash_ok']!, ctx);
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec, store: store)));
    expect(find.text('a\nb'), findsNothing);

    await t.tap(find.text('ls -la'));
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsOneWidget);

    // The row scrolls out of the mounted window and back in.
    await t.pumpWidget(host(const SizedBox.shrink()));
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec, store: store)));
    expect(find.text('a\nb'), findsOneWidget,
        reason: 'the user opened this card; a remount must not close it');

    // A different card in the same list is unaffected.
    await t.pumpWidget(host(
        ToolCard(l10n: stringsFor('en'), id: 'b', spec: reg.build(rows['bash_ok']!, ctx), store: store)));
    expect(find.text('a\nb'), findsNothing);
  });

  testWidgets('without a store the card follows the auto rules', (t) async {
    final spec = reg.build(rows['bash_ok']!, ctx);
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec)));
    await t.tap(find.text('ls -la'));
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsOneWidget);
    await t.pumpWidget(host(const SizedBox.shrink()));
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec)));
    expect(find.text('a\nb'), findsNothing,
        reason: 'no store: state is only the widget, so it resets');
  });
}
