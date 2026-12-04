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
import 'package:reev_session_pane/reev_session_pane.dart' show TimelineView;
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

class _Transport implements ConversationTransport {
  void Function(String, ConversationFrame)? onFrame;
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    this.onFrame = onFrame;
    return const SubscribeAck('sub1');
  }

  @override
  Future<void> unsubscribe(String id) async {}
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
  Future<SendResult> sendText(SendTextRequest r) async =>
      const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}

List<Row> rows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'شغّل الفحص ده', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'reasoning', 'text': 'Running the settings lane checks first.', 'turnId': 't1', 'durationMs': 4000},
      {'rowId': 4, 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Bash', 'status': 'running',
       'input': {'command': 'flutter test test/settings'}, 'turnId': 't1'},
      {'rowId': 5, 'kind': 'assistantText', 'text': 'الفحص شغال، هرجعلك بالنتيجة.', 'turnId': 't1'},
    ];

const _runs = {
  'runs': [
    {'runId': 'run-7', 'status': 'running', 'nodesSettled': 3, 'nodesTotal': 5},
    {'runId': 'run-9', 'status': 'pending'},
  ]
};

const _works = [
  {'workId': 'run-7', 'kind': 'workflow', 'title': 'Migrate settings to the new schema', 'status': 'running'},
  {'workId': 'work-bash', 'kind': 'bash', 'title': 'pnpm test --filter settings', 'status': 'running'},
  {'workId': 'run-9', 'kind': 'workflow', 'title': 'Nightly API contract sweep', 'status': 'running'},
];

Map<String, dynamic> control({bool running = true}) => {
      'canStop': running,
      'activeWorks': [
        {'startedAt': DateTime.now().millisecondsSinceEpoch - 42000}
      ]
    };

ConversationFrame frame({
  bool queue = false,
  bool pausedQueue = false,
  bool quota = false,
  bool status = true,
  bool running = true,
}) =>
    ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows(), totalCount: 5, firstRowId: 1),
        workflowRuns: status ? _runs : null,
        rest: {
          'control': control(running: running),
          if (status) 'goal': {'objective': 'Green the settings lane and ship the panel', 'iteration': 2, 'status': 'active'},
          if (status) 'backgroundWorks': _works,
          if (status)
            'plan': {
              'items': [
                {'id': 'p1', 'content': 'Read the reference status panel', 'status': 'completed'},
                {'id': 'p2', 'content': 'Move the panel to the top of the pane', 'status': 'completed'},
                {'id': 'p3', 'content': 'Cut the collapse behaviour as d206b', 'status': 'inProgress'},
                {'id': 'p4', 'content': 'Render it on the phone', 'status': 'pending'},
              ],
            },
          'queue': {
            'autoDrain': !pausedQueue,
            'items': queue || pausedQueue
                ? [
                    {'queueItemId': 'q1', 'text': 'then the works list'},
                    {'queueItemId': 'q2', 'text': 'and the panes'},
                  ]
                : <Map<String, dynamic>>[],
          },
          if (quota)
            'quotaBanner': {
              'kind': 'provider-limited',
              'providerLimitedMessage': 'Provider rate limit reached, retrying in 30s',
              'dismissKey': 'k1',
              'dismissible': true,
            },
        },
      ),
      toSeq: 1,
    );

Future<void> shot(WidgetTester t,
    {required Size physical,
    required double dpr,
    required ConversationFrame f,
    required String out,
    double textScale = 1,
    bool expand = false}) async {
  t.view.physicalSize = physical;
  t.view.devicePixelRatio = dpr;
  if (textScale != 1) t.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  addTearDown(t.view.reset);
  final tr = _Transport();
  await t.pumpWidget(ProviderScope(
    overrides: [
      localeProvider.overrideWith((_) => const Locale('en')),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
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
  tr.onFrame!('sub1', f);
  for (var i = 0; i < 10; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
  if (expand) {
    await t.tap(find.byKey(const Key('status-capsule')));
    await t.pump();
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
  }
  final panels = find.byType(ReevStatusPanel);
  final timeline = t.getRect(find.byType(TimelineView));
  final composer = t.getRect(find.byType(ReevComposerView));
  final panelText = panels.evaluate().isEmpty
      ? 'absent'
      : '${t.getRect(panels).height.toStringAsFixed(1)}dp';
  debugPrint('MEASURE $out panel=$panelText '
      'timelineH=${timeline.height.toStringAsFixed(1)} '
      'composerTop=${composer.top.toStringAsFixed(1)} '
      'viewportH=${physical.height / dpr}');
  await t.runAsync(() async {
    final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
    final img = await b.toImage(pixelRatio: dpr);
    final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
    Directory('/tmp/shot').createSync(recursive: true);
    File(out).writeAsBytesSync(bytes!.buffer.asUint8List());
  });
  debugPrint('EXC ${t.takeException()}');
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('390 common case: panel visible, no banners', (t) async {
    await shot(t,
        physical: const Size(1170, 2532),
        dpr: 3,
        f: frame(),
        out: '/tmp/shot/status_panel_390_common.png');
  });

  testWidgets('390 baseline: same session, panel suppressed (timeline room)', (t) async {
    await shot(t,
        physical: const Size(1170, 2532),
        dpr: 3,
        f: frame(status: false, running: false),
        out: '/tmp/shot/status_panel_390_baseline.png');
  });

  testWidgets('390 banner case: panel gone, banners where they were', (t) async {
    await shot(t,
        physical: const Size(1170, 2532),
        dpr: 3,
        f: frame(queue: true, pausedQueue: true, quota: true),
        out: '/tmp/shot/status_panel_390_banner.png');
  });

  testWidgets('390 d206b: collapsed capsule naming the current step', (t) async {
    await shot(t,
        physical: const Size(1170, 2532),
        dpr: 3,
        f: frame(),
        out: '/tmp/shot/status_capsule_390.png');
  });

  testWidgets('390 d206b: the same panel tapped open', (t) async {
    await shot(t,
        physical: const Size(1170, 2532),
        dpr: 3,
        f: frame(),
        out: '/tmp/shot/status_expanded_390.png',
        expand: true);
  });

  testWidgets('320 d206b: capsule at 2x text scale', (t) async {
    await shot(t,
        physical: const Size(640, 1280),
        dpr: 2,
        f: frame(),
        out: '/tmp/shot/status_capsule_320_2x.png',
        textScale: 2);
  });

  testWidgets('wide: panel visible, no banners', (t) async {
    await shot(t,
        physical: const Size(1100, 900),
        dpr: 1,
        f: frame(),
        out: '/tmp/shot/status_panel_wide.png');
  });
}
