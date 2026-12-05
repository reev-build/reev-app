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

Future<void> pump(WidgetTester t, ConversationFrame frame, {Size? size}) async {
  t.view.physicalSize = size ?? const Size(1080, 2400);
  t.view.devicePixelRatio = 3;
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
    child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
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

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('status panel mounts above the composer with every live section',
      (t) async {
    await pump(t, populated());

    expect(find.byType(ReevStatusPanel), findsOneWidget);
    // Collapsed by default: one compact capsule, no card sections yet.
    final capsule = find.byKey(const Key('status-capsule'));
    expect(capsule, findsOneWidget);
    expect(t.getRect(capsule).height, lessThanOrEqualTo(40),
        reason: 'the capsule is a chip, not the card');
    expect(find.text('Background work (2)'), findsNothing);
    // The capsule names what the session is doing: no plan here, so the goal.
    expect(
        t.widget<Text>(find.byKey(const Key('status-capsule-text'))).data,
        'Green the settings lane');

    await expandPanel(t);

    // Working line, goal line with iteration, queued count.
    expect(find.text('Working'), findsOneWidget);
    expect(find.textContaining('Green the settings lane'), findsOneWidget);
    expect(find.textContaining('Iteration 2'), findsOneWidget);
    expect(find.text('\u2066+2\u2069'), findsOneWidget);

    // Works: header counts the two running works, not the completed one.
    expect(find.text('Background work (2)'), findsOneWidget);
    // Joined row: title comes from the backgroundWork, steps from the run.
    expect(find.text('Migrate settings to the new schema'), findsOneWidget);
    expect(find.text('\u20663/5\u2069'), findsOneWidget);
    // Skew row: a running work with no run row still shows.
    expect(find.text('pnpm test --filter settings'), findsOneWidget);
    // A finished run is not in the works section.
    expect(find.text('Finished run'), findsNothing);
  });

  testWidgets('status panel never overlaps the composer', (t) async {
    await pump(t, populated(), size: const Size(1170, 2532)); // 390 x 844 dp
    final panel = t.getRect(find.byType(ReevStatusPanel));
    final field = t.getRect(find.byType(ReevComposerView));
    expect(panel.bottom, lessThanOrEqualTo(field.top),
        reason: 'the status card must sit above the composer, not over it');
    expect(panel.left, greaterThanOrEqualTo(0));
    expect(panel.right, lessThanOrEqualTo(390));
    expect(t.takeException(), isNull);
  });

  testWidgets('the expanded card collapses back to the capsule', (t) async {
    await pump(t, populated(), size: const Size(1170, 2532));
    await expandPanel(t);
    expect(find.text('Background work (2)'), findsOneWidget);
    await t.tap(find.byKey(const Key('status-collapse')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('Background work (2)'), findsNothing);
    expect(find.byKey(const Key('status-capsule')), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('status panel stays readable at 2x text scale', (t) async {
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await pump(t, populated(), size: const Size(1170, 2532));
    expect(find.byType(ReevStatusPanel), findsOneWidget);
    await expandPanel(t);
    expect(find.text('Background work (2)'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('status panel is absent when the session has no live content',
      (t) async {
    await pump(
        t,
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(window: rows(), totalCount: 3, firstRowId: 1)),
            toSeq: 1));
    expect(find.byType(ReevStatusPanel), findsNothing);
  });

  testWidgets('a visible quota banner no longer hides the panel', (t) async {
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
    expect(find.text('Provider rate limit reached'), findsOneWidget);
    // d236: the banner is a composer-side block, the panel is pane-side, so
    // the rate limit no longer takes the status away exactly when the user
    // needs to see what the session is doing.
    expect(find.byType(ReevStatusPanel), findsOneWidget);
    expect(find.byKey(const Key('status-capsule')), findsOneWidget);
  });

  testWidgets('a paused queue banner no longer hides the panel', (t) async {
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
                  'queue': {
                    'autoDrain': false,
                    'items': (base.snapshot!.rest['queue'] as Map)['items'],
                  },
                }),
            toSeq: 1));
    expect(find.byKey(const Key('queue-paused-banner')), findsOneWidget);
    expect(find.byType(ReevStatusPanel), findsOneWidget);
    expect(find.byKey(const Key('status-capsule')), findsOneWidget);
  });
}
