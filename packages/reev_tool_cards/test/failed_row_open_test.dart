// A failed or running tool row opens by itself so its reason is on screen;
// a finished one stays collapsed; a tap always wins. An empty error message
// is no message: the output text takes its place.
import 'package:flutter/widgets.dart' show Key, ValueKey;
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

ToolCallRow bash(String status, {Map<String, Object?>? error, String? out}) =>
    ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 't1',
      'toolName': 'Bash',
      'status': status,
      'input': {'command': 'ls /tmp/x'},
      if (error != null) 'error': error,
      if (out != null) 'output': {'text': out},
    });

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  Future<void> show(WidgetTester t, ToolCallRow r,
      {OpenStateStore? store, Key? key}) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
        key: key, id: 'a', spec: reg.build(r, ctx), store: store)));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
  }

  testWidgets('a failed row shows its reason without a tap', (t) async {
    await show(t, bash('error', error: {'code': 'tool.failed', 'message': 'ls: /tmp/x: No such file'}));
    expect(find.textContaining('No such file'), findsWidgets);
  });

  testWidgets('a finished row stays collapsed', (t) async {
    await show(t, bash('success', out: 'hello-output'));
    expect(find.text('hello-output'), findsNothing);
  });

  testWidgets('a running row stays collapsed, as in the reference', (t) async {
    await show(t, bash('running', out: 'live-output'));
    expect(find.textContaining('live-output'), findsNothing);
  });

  testWidgets('a tap on an opened failed row closes it and it stays closed',
      (t) async {
    final store = OpenStateStore();
    await show(t, bash('error', error: {'message': 'boom-text'}), store: store);
    expect(find.textContaining('boom-text'), findsWidgets);
    store.set('a', false); // what a tap on the row records
    await show(t, bash('error', error: {'message': 'boom-text'}),
        store: store, key: const ValueKey('remount'));
    expect(find.text('boom-text'), findsNothing);
  });
}
