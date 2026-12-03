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

void main() {
  setUpAll(loadReevTestFonts);
  testWidgets('session screen idle shot', (t) async {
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
    tr.onFrame!('sub1', snap(idleRows()));
    for (var i = 0; i < 8; i++) { await t.pump(const Duration(milliseconds: 150)); }
    // Completed turn, collapsed (auto, no tap).
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 3);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/session_done_collapsed_en.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    await t.tap(find.byKey(const Key('worked-for')));
    for (var i = 0; i < 5; i++) { await t.pump(const Duration(milliseconds: 150)); }
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 3);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/session_idle_en.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    debugPrint('EXC ${t.takeException()}');
  });

  testWidgets('session screen running shot', (t) async {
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
    tr.onFrame!('sub1', snapRunning());
    for (var i = 0; i < 8; i++) { await t.pump(const Duration(milliseconds: 150)); }
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 3);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/session_running_en.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    debugPrint('EXC ${t.takeException()}');
  });

  testWidgets('turn navigator shot (wide pane)', (t) async {
    t.view.physicalSize = const Size(2200, 1400);
    t.view.devicePixelRatio = 2;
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
    final rows = <Row>[];
    var id = 0;
    const qs = [
      'Set up the Flutter workspace and check the build',
      'Why does login fail on Android?',
      'Add a settings page with the MCP servers list',
      'Summarize what changed in the last hour',
      'Now run the tests and tell me what broke',
      'Draft a reply to the customer email',
    ];
    for (var i = 0; i < qs.length; i++) {
      rows.add({'rowId': ++id, 'kind': 'turnHeader', 'turnId': 't$i'});
      rows.add({'rowId': ++id, 'kind': 'userInput', 'origin': 'realUser', 'text': qs[i], 'turnId': 't$i'});
      rows.add({'rowId': ++id, 'kind': 'assistantText', 'text': 'Answer $i: ${'detail ' * 40}', 'turnId': 't$i'});
    }
    tr.onFrame!('sub1', snap(rows));
    for (var i = 0; i < 10; i++) { await t.pump(const Duration(milliseconds: 150)); }
    expect(find.byKey(const ValueKey('turn-nav-rail')), findsOneWidget);
    var bars = 0;
    for (var i = 0; i < 12; i++) {
      if (find.byKey(ValueKey('turn-nav-item-$i')).evaluate().isNotEmpty) bars++;
    }
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 2);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      Directory('/tmp/shot').createSync(recursive: true);
      File('/tmp/shot/turn_nav_en.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    });
    // The rail must never draw over the content column: measured against the
    // laid-out text rects, not hardcoded offsets.
    final barRects = <Rect>[];
    for (var i = 0; i < 20; i++) {
      final f = find.byKey(ValueKey('turn-nav-item-$i'));
      if (f.evaluate().isEmpty) continue;
      barRects.add(t.getRect(f));
    }
    expect(barRects, isNotEmpty);
    final contentRects = <Rect>[
      for (final e in find.textContaining('Answer ').evaluate())
        if (e.renderObject is RenderBox)
          (e.renderObject as RenderBox).localToGlobal(Offset.zero) &
              (e.renderObject as RenderBox).size,
      for (final q in qs)
        if (find.text(q).evaluate().isNotEmpty) t.getRect(find.text(q)),
    ];
    expect(contentRects, isNotEmpty);
    for (final bar in barRects) {
      for (final content in contentRects) {
        expect(bar.overlaps(content), isFalse,
            reason: 'bar $bar overlaps content $content');
      }
    }

    // Behaviour: tapping the first bar brings the oldest query on screen.
    expect(find.text(qs.first), findsNothing);
    await t.tap(find.byKey(const ValueKey('turn-nav-item-0')));
    for (var i = 0; i < 120; i++) {
      await t.pump(const Duration(milliseconds: 16));
    }
    expect(find.text(qs.first), findsOneWidget);
    debugPrint('EXC ${t.takeException()}');
  });
}
