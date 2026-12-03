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
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async => const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}



List<Row> idleRows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'ازيك عامل اب', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'reasoning', 'text': 'The user says hello in Egyptian Arabic. I should greet back with a short reply.', 'turnId': 't1', 'durationMs': 2000},
      {'rowId': 4, 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Bash', 'status': 'success',
       'input': {'command': "TZ=Africa/Cairo date '+%H:%M %A %d/%m'"}, 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': 'صباح الخير يا قائد. الحمد لله، كله تمام وفي الخدمة.', 'turnId': 't1', 'createdAt': DateTime(2026, 12, 3, 11, 53).millisecondsSinceEpoch},
    ];

ConversationFrame snapRunning() {
  final rows = idleRows().sublist(0, 4);
  rows[3] = {...rows[3], 'status': 'running', 'subLabel': "TZ=Africa/Cairo date '+%H:%M %A %d/%m' (server label)"};
  return ConversationFrame.snapshot(
      ConversationSnapshot(
          seq: 1,
          rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1),
          rest: {
            'control': {
              'canStop': true,
              'activeWorks': [
                {'startedAt': DateTime.now().millisecondsSinceEpoch - 17000}
              ]
            }
          }),
      toSeq: 1);
}

ConversationFrame snap(List<Row> rows) => ConversationFrame.snapshot(
    ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1)),
    toSeq: 1);


Map<String, dynamic> subagentRest({required bool running}) => {
      'subagents': {
        'revision': 3,
        'childSessionIds': ['child-1', 'child-2'],
        'running': running
            ? [
                {'childSessionId': 'child-2', 'title': 'Nightly API sweep'}
              ]
            : const [],
        'endedTotal': running ? 1 : 2,
      }
    };

List<Row> plainRows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'sweep the API', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'Sweep running.', 'turnId': 't1',
       'createdAt': DateTime(2026, 12, 4, 0, 45).millisecondsSinceEpoch},
    ];

ConversationFrame snapWith(Map<String, dynamic> rest) => ConversationFrame.snapshot(
    ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: plainRows(), totalCount: 3, firstRowId: 1),
        rest: rest),
    toSeq: 1);

void main() {
  setUpAll(loadReevTestFonts);
  testWidgets('an ended child keeps its row, its title and its tap', (t) async {
    t.view.physicalSize = const Size(1080, 2400);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final tr = _Transport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        localeProvider.overrideWith((_) => const Locale('en')),
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(_Port()),
        modelCatalogProvider.overrideWithValue(const ModelCatalog(
            [ProviderOption('deepseek', 'DeepSeek')], [
          ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2',
              thoughtLevels: ['Off', 'On'],
              thoughtValues: ['off', 'on'],
              defaultThought: 'on')
        ])),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('mobile', 'host', null),
            )),
      ],
      child: RepaintBoundary(
          key: const Key('shot'),
          child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1')))),
    ));
    await t.pump(const Duration(milliseconds: 400));
    tr.onFrame!('sub1', snapWith(subagentRest(running: true)));
    for (var i = 0; i < 8; i++) { await t.pump(const Duration(milliseconds: 150)); }
    // Live child: a row with its own title, no finished state.
    expect(find.text('Nightly API sweep'), findsOneWidget);
    // child-1 ended without ever being seen running, so it has no title and
    // is suppressed; child-2 is still live.
    expect(find.text('Finished'), findsNothing);
    expect(find.text('child-1'), findsNothing);

    // The child ends: the row must survive with its title and read as finished.
    tr.onFrame!('sub1', snapWith(subagentRest(running: false)));
    for (var i = 0; i < 8; i++) { await t.pump(const Duration(milliseconds: 150)); }
    expect(find.text('Nightly API sweep'), findsOneWidget,
        reason: 'an ended child keeps the title it had while running');
    expect(find.text('Finished'), findsOneWidget,
        reason: 'the child we watched ends and stays; one row, not two');
    expect(find.text('child-1'), findsNothing,
        reason: 'an unknown title is never shown as an engine id');
    // Still tappable: the row opens the child session (read-only pane).
    final tile = find.ancestor(
        of: find.text('Nightly API sweep'), matching: find.byType(ListTile));
    expect(tile, findsOneWidget);
    expect(t.widget<ListTile>(tile).onTap, isNotNull);
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 3);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/subagent_ended_rows.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    debugPrint('EXC ${t.takeException()}');
  });
}
