import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart' show MissingPluginException;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'support/test_sessions_index.dart';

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
      {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'Ship the status panel', 'turnId': 't1'},
      {'rowId': 3, 'kind': 'assistantText', 'text': 'On it.', 'turnId': 't1'},
    ];

/// One snapshot with something in every section the panel can show tonight:
/// a live turn, a goal, queued inputs, one workflow run joined to its work,
/// and one running work with no run row (the older-CLI skew case).
ConversationFrame populated() => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: rows(), totalCount: 3, firstRowId: 1),
        workflowRuns: {
          'runs': [
            {'runId': 'run-7', 'status': 'running', 'nodesSettled': 3, 'nodesTotal': 5},
            {'runId': 'run-done', 'status': 'completed'},
          ]
        },
        rest: {
          'control': {
            'canStop': true,
            'activeWorks': [
              {'startedAt': DateTime.now().millisecondsSinceEpoch - 5000}
            ]
          },
          'goal': {'objective': 'Green the settings lane', 'iteration': 2, 'status': 'active'},
          'backgroundWorks': [
            {'workId': 'run-7', 'kind': 'workflow', 'title': 'Migrate settings to the new schema', 'status': 'running'},
            {'workId': 'work-bash', 'kind': 'bash', 'title': 'pnpm test --filter settings', 'status': 'running'},
            {'workId': 'run-done', 'kind': 'workflow', 'title': 'Finished run', 'status': 'completed'},
          ],
          'plan': {
            'items': [
              {'id': 'p1', 'content': 'Map the settings lane', 'status': 'completed'},
              {'id': 'p2', 'content': 'Port the status panel', 'status': 'in_progress'},
              {'id': 'p3', 'content': 'Cut the patch', 'status': 'pending'},
            ],
          },
          'subagents': {
            'revision': 2,
            'childSessionIds': ['c1', 'c2', 'c3'],
            'running': [
              {'childSessionId': 'c1', 'title': 'Map the settings lane', 'subagentType': 'Explore', 'startedAt': DateTime.now().millisecondsSinceEpoch - 84000, 'controlWorkId': 'w-c1', 'cancellable': true},
              {'childSessionId': 'c2', 'title': 'Check the composer goldens', 'subagentType': 'Explore', 'startedAt': DateTime.now().millisecondsSinceEpoch - 320000},
            ],
          },
          'queue': {
            'autoDrain': true,
            'items': [
              {'queueItemId': 'q1', 'text': 'then the works list'},
              {'queueItemId': 'q2', 'text': 'and the panes'},
            ],
          },
        },
      ),
      toSeq: 1,
    );

Future<void> pump(WidgetTester t, ConversationFrame frame,
    {Size? size, String theme = 'dark', String locale = 'en'}) async {
  t.view.physicalSize = size ?? const Size(1080, 2400);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  final tr = _Transport();
  await t.pumpWidget(ProviderScope(
    overrides: [
      demoSessionsIndexOverride,
      localeProvider.overrideWith((_) => Locale(locale)),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      themeModeProvider.overrideWith(
          (_) => theme == 'light' ? ReevThemeMode.zaiLight : ReevThemeMode.zaiDark),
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
  tr.onFrame!('sub1', frame);
  for (var i = 0; i < 8; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
}

/// d206b: the panel ships collapsed as a capsule (reference
/// ConversationStatusPanel `variant === "mini"`); tapping it expands the card.
Future<void> expandPanel(WidgetTester t) async {
  final capsule = find.byKey(const Key('status-capsule'));
  expect(capsule, findsOneWidget);
  await t.tap(capsule);
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
}


/// Renders the status panel exactly as the app mounts it: dark and light, en
/// and ar, capsule and card, plus one card with the quota banner above the
/// composer. Not a golden: the PNGs are written to /tmp/shot and never
/// compared, so this harness reproduces every render attached to the patch.
Future<void> shot(WidgetTester t, String name) async {
  await t.runAsync(() async {
    final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
    final img = await b.toImage(pixelRatio: 1);
    final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
    Directory('/tmp/shot').createSync(recursive: true);
    File('/tmp/shot/$name.png').writeAsBytesSync(bytes!.buffer.asUint8List());
  });
}

void main() {
  setUpAll(loadReevTestFonts);

  for (final theme in ['dark', 'light']) {
    for (final locale in ['en', 'ar']) {
      testWidgets('status panel shots $theme $locale', (t) async {
        await pump(t, populated(), theme: theme, locale: locale);
        // Collapsed: the capsule at the pane's top edge, over the timeline.
        await shot(t, 'status_capsule_${theme}_$locale');
        await expandPanel(t);
        await shot(t, 'status_card_${theme}_$locale');
        // A platform channel the test host does not implement (connectivity)
        // is a harness gap, not a render failure; anything else fails the shot.
        final ex = t.takeException();
        expect(ex == null || ex is MissingPluginException, isTrue,
            reason: '$ex');
      });
    }
  }

  testWidgets('status card with the quota banner', (t) async {
    final base = populated();
    await pump(
        t,
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: base.snapshot!.rows,
                workflowRuns: base.snapshot!.workflowRuns,
                rest: {
                  ...base.snapshot!.rest,
                  'quotaBanner': {
                    'kind': 'provider-limited',
                    'providerLimitedMessage': 'Provider rate limit reached',
                    'dismissKey': 'k1',
                  },
                }),
            toSeq: 1));
    await expandPanel(t);
    await shot(t, 'status_card_quota_dark_en');
    expect(t.takeException(), isNull);
  });
}
