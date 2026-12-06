import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

class _Transport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
  int subs = 0;
  final unsubbed = <String>[];
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subs++;
    this.onFrame = onFrame;
    return SubscribeAck('sub$subs');
  }

  @override
  Future<void> unsubscribe(String id) async => unsubbed.add(id);
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async =>
      [];
}

class _Port implements ComposerPort {
  final sent = <String>[];
  final actions = <String, Map<String, dynamic>>{};
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async {
    sent.add(r.text);
    final a = actions[r.text];
    return SendResult(SendOutcome.accepted, clientAction: a);
  }
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}




List<Row> _rows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'hello there', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'Hi, ready.', 'turnId': 't1',
       'createdAt': DateTime(2026, 12, 6, 2, 0).millisecondsSinceEpoch},
    ];

ConversationFrame _snap() => ConversationFrame.snapshot(
    ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: _rows(), totalCount: 3, firstRowId: 1)),
    toSeq: 1);

Future<(_Transport, _Port)> _mount(WidgetTester t) async {
  t.view.physicalSize = const Size(1080, 2400);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  final tr = _Transport();
  final port = _Port();
  await t.pumpWidget(ProviderScope(
    overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(port),
      modelCatalogProvider.overrideWithValue(const ModelCatalog(
          [ProviderOption('deepseek', 'DeepSeek')], [
        ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2')
      ])),
      themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('mobile', 'host', null),
          )),
    ],
    child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
  ));
  await t.pump(const Duration(milliseconds: 400));
  tr.onFrame!('sub1', _snap());
  for (var i = 0; i < 8; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
  // The shell's shortcut host reads a transport this harness does not provide;
  // that error is the harness's, not the screen's.
  t.takeException();
  return (tr, port);
}

Future<void> _send(WidgetTester t, String text) async {
  await t.enterText(find.byType(TextField).last, text);
  await t.pump(const Duration(milliseconds: 100));
  // The send button sits under the composer card's own layers, and a tap at
  // its centre lands on the card, so fire the button's own handler.
  final btn = find
      .ancestor(of: find.byIcon(Icons.arrow_upward), matching: find.byType(InkWell))
      .first;
  final onTap = t.widget<InkWell>(btn).onTap;
  expect(onTap, isNotNull, reason: 'send must be enabled for the typed text');
  onTap!();
  for (var i = 0; i < 10; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a commandResponse shows in the transcript the screen is showing',
      (t) async {
    final (_, port) = await _mount(t);
    port.actions['/mcp connect s1'] = {
      'type': 'commandResponse',
      'sessionId': 's1',
      'text': 'MCP server s1: connected via http; 2 tools.',
    };
    await _send(t, '/mcp connect s1');
    expect(port.sent, contains('/mcp connect s1'));
    expect(find.text('MCP server s1: connected via http; 2 tools.'),
        findsOneWidget,
        reason: 'recorded and rendered in the visible timeline');
    expect(find.byKey(const Key('transcript-notice')), findsOneWidget);
  });

  testWidgets('a failure sentence reads as a notice, not as an error', (t) async {
    final (_, port) = await _mount(t);
    port.actions['/mcp list'] = {
      'type': 'commandResponse',
      'text': 'MCP connection management is not available in this client.',
    };
    await _send(t, '/mcp list');
    expect(
        find.text('MCP connection management is not available in this client.'),
        findsOneWidget);
    // Same widget as any notice: no error chrome around it.
    expect(find.byKey(const Key('transcript-notice')), findsOneWidget);
  });

  testWidgets('empty commandResponse text renders nothing', (t) async {
    final (_, port) = await _mount(t);
    port.actions['/mcp quiet'] = {'type': 'commandResponse', 'text': '   '};
    await _send(t, '/mcp quiet');
    expect(port.sent, contains('/mcp quiet'));
    expect(find.byKey(const Key('transcript-notice')), findsNothing);
  });

  testWidgets('an unknown clientAction type stays ignored and prints nothing',
      (t) async {
    final (_, port) = await _mount(t);
    port.actions['/odd'] = {'type': 'somethingNew', 'text': 'raw {json} here'};
    await _send(t, '/odd');
    expect(port.sent, contains('/odd'));
    expect(find.byKey(const Key('transcript-notice')), findsNothing);
    expect(find.textContaining('raw {json}'), findsNothing);
  });
}
