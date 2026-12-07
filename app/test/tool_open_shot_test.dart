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



ConversationFrame snap(List<Row> rows) => ConversationFrame.snapshot(
    ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows, totalCount: rows.length, firstRowId: 1)),
    toSeq: 1);

List<Row> openRows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'شغل التست وشوف النتيجة', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'reasoning', 'text': 'Run the suite and read what it says.', 'turnId': 't1', 'durationMs': 1200},
      {
        'rowId': 4,
        'kind': 'toolCall',
        'toolCallId': 'tc1',
        'toolName': 'Bash',
        'status': 'success',
        'input': {'command': 'flutter test test/sidebar_test.dart'},
        'output': {'text': '00:04 +12: All tests passed!'},
        'turnId': 't1',
      },
      {
        'rowId': 5,
        'kind': 'toolCall',
        'toolCallId': 'tc2',
        'toolName': 'Read',
        'status': 'success',
        'input': {'file_path': '/w/lib/sidebar/sidebar.dart'},
        'turnId': 't1',
      },
      {'rowId': 6, 'kind': 'assistantText', 'text': 'الاختبارات كلها عدت.', 'turnId': 't1'},
    ];

void main() {
  setUpAll(loadReevTestFonts);
  testWidgets('a body-bearing tool row is open in a real transcript',
      (t) async {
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
    tr.onFrame!('sub1', snap(openRows()));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    // The finished turn starts collapsed; open it to see the rows.
    final worked = find.byKey(const Key('worked-for'));
    if (worked.evaluate().isNotEmpty) {
      await t.tap(worked);
      for (var i = 0; i < 8; i++) {
        await t.pump(const Duration(milliseconds: 150));
      }
    }
    debugPrint('OPEN-BODY=${find.textContaining('All tests passed').evaluate().length}');
    debugPrint('READ-CLOSED=${find.text('/w/lib/sidebar/sidebar.dart').evaluate().length}');
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 3);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/tool_row_open_en.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    debugPrint('EXC ${t.takeException()}');
  });
}
