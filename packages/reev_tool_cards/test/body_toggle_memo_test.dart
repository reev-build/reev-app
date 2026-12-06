// The toggles inside an open card ("Show full command", "View call details")
// are the reader's choice. The lazy list disposes a row scrolled far away, so
// they have to live in the card's store, not in the body's own State.
import 'package:flutter/widgets.dart' show Key, ValueKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
            body: SizedBox(
                width: 390, child: SingleChildScrollView(child: child))),
      ),
    );

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  const en = ToolStrings('en');

  Future<void> mount(WidgetTester t, ToolCallRow r, OpenStateStore store,
      {Key? key}) async {
    await t.pumpWidget(host(
        ToolCard(
            key: key,
            id: r.toolCallId,
            spec: reg.build(r, ctx),
            store: store,
            l10n: en)));
    await t.pump();
    await t.pump(const Duration(seconds: 1)); // let the route settle
  }

  testWidgets('"Show full command" survives the card being remounted',
      (t) async {
    final store = OpenStateStore();
    final long = 'echo ${'x' * 200}';
    final r = ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 'b1',
      'toolName': 'Bash',
      'status': 'success',
      'input': {'command': long},
      'output': {'text': 'done'},
    });
    await mount(t, r, store);
    await t.tap(find.byType(ToolCard)); // open the card
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    await t.tap(find.text(en.t('showFullCommand')));
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    expect(find.text(en.t('collapse')), findsOneWidget);

    await t.pumpWidget(host(const SizedBox())); // row disposed
    await mount(t, r, store, key: const ValueKey('again')); // built again
    expect(find.text(en.t('collapse')), findsOneWidget,
        reason: 'the command stays expanded');
  });

  testWidgets('"View call details" survives the card being remounted',
      (t) async {
    final store = OpenStateStore();
    final r = ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 'm1',
      'toolName': 'mcp__plugin:acme:firebase__firebase_get_environment',
      'input': {'project': 'demo'},
      'status': 'success',
      'output': {
        'text': 'ok',
        'display': {
          'kind': 'mcp_tool',
          'serverName': 'plugin:acme:firebase',
          'toolName': 'firebase_get_environment',
          'description': 'DESCRIPTION-MARKER'
        }
      },
    });
    await mount(t, r, store);
    await t.tap(find.byType(ToolCard));
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    expect(find.text('DESCRIPTION-MARKER'), findsNothing);
    await t.tap(find.text('View call details'));
    await t.pump();
    await t.pump(const Duration(seconds: 1));
    expect(find.text('DESCRIPTION-MARKER'), findsOneWidget);

    await t.pumpWidget(host(const SizedBox()));
    await mount(t, r, store, key: const ValueKey('again'));
    expect(find.text('DESCRIPTION-MARKER'), findsOneWidget,
        reason: 'the details stay open');
  });
}
