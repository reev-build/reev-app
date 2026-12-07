// The Bash card's empty state: "No output." belongs to a row that has
// stopped. While a command is still running the reference draws nothing
// (execute.tsx:318-326 @82a618d4), so a live card must not claim it produced no output.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
            body: SizedBox(
                width: 360, child: SingleChildScrollView(child: child))),
      ),
    );

ToolCallRow bash(String status) => ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 't1',
      'toolName': 'Bash',
      'status': status,
      'input': {'command': 'sleep 5'},
    });

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  testWidgets('a running command with no output says nothing', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(bash('running'), ctx))));
    await t.tap(find.text('sleep 5').first);
    // A running card animates, so settle would never return; two frames is
    // enough for the panel to build.
    await t.pump();
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('No output.'), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('a finished command with no output says No output.', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(bash('success'), ctx))));
    await t.tap(find.text('sleep 5').first);
    await t.pumpAndSettle();
    expect(find.text('No output.'), findsOneWidget);
  });

  testWidgets('a finished command with output shows it, not the empty state',
      (t) async {
    final row = ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 't1',
      'toolName': 'Bash',
      'status': 'success',
      'input': {'command': 'ls'},
      'output': {'text': 'a\nb'},
    });
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(row, ctx))));
    await t.tap(find.text('ls').first);
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsOneWidget);
    expect(find.text('No output.'), findsNothing);
  });
}
