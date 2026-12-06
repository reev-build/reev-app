// The turn error reaches the screen end to end.
//
// The seam has three hops. engine.rs stamps errorKind / errorRetryable /
// errorPermanent on turn.error; v4_bridge.rs maps that to control.lastError with
// phase "error" - message = the body's first line, detail = the whole body only
// when it has more than one line, turnId for the trace - and the app's
// ChatErrorBanner words the line and offers the retry.
//
// The app half has been green since d262 against a control block that nothing
// ever produced, which is the shape of a screen that is green because the
// failure had nowhere to go. These tests feed the payload the bridge builds,
// through the frame the screen actually reads, and assert the two things a user
// gets from a failed turn: a line they can read, and a retry they can press.
//
// They are load-bearing in both directions. If the controller stops reading
// control.lastError nothing renders and every case here fails; if the banner
// stops rendering the message the text assertions have nothing to find.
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
import 'support/test_sessions_index.dart';

/// Records the commands the screen sends without ever connecting.
class _RecordingTransport extends ReevWsConversationTransport {
  _RecordingTransport()
      : super(ReevWsClient(
          ReevWsConfig(
              uri: Uri.parse('wss://example.invalid/ws'),
              token: 't',
              clientId: 'c'),
          connector: (uri, headers) =>
              throw StateError('offline test transport'),
        ));

  final sent = <(String, String?, Map<String, dynamic>)>[];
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
          {required int beforeRowId, required int limit}) async => [];

  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
    bool checkBase = true,
  }) async {
    sent.add((type, sessionId, payload));
    return CommandAckResult(commandId ?? 'cmd-1', 'accepted', baseRevision ?? 1);
  }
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
  Future<String> uploadAttachment(
          String id, String n, void Function(double) p) async => 'r';
}

List<Row> _rows() => [
      {
        'rowId': 1,
        'entityId': 'e1',
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'list the files in this project',
        'turnId': 't1'
      },
      {
        'rowId': 2,
        'entityId': 'e2',
        'kind': 'toolCall',
        'toolCallId': 'tc1',
        'toolName': 'Bash',
        'status': 'success',
        'input': {'command': 'ls'},
        'turnId': 't1'
      },
    ];

/// The turn.error mapping in v4_bridge.rs, rebuilt here field for field so the
/// app is fed the shape the protocol actually emits rather than a convenient
/// one: `kind` is the engine's code ("failed" when the engine had none), the
/// flags say whether a retry could help, `message` is the body's FIRST line and
/// `detail` carries the whole body only when it has more than one line.
Map<String, dynamic> _lastError({
  required String kind,
  required String body,
  bool retryable = true,
  bool permanent = false,
  String turnId = 't1',
}) {
  final lines = body.split('\n');
  return {
    'kind': kind,
    'retryable': retryable,
    'permanent': permanent,
    'turnId': turnId,
    if (lines.first.isEmpty)
      'message': null
    else ...{
      'message': lines.first,
      if (lines.length > 1) 'detail': body,
    },
  };
}

/// The control patch the bridge pushes with phase "error", with the same
/// envelope fields control() fills in (v4_bridge.rs:54-59).
Map<String, dynamic> _errorControl(Map<String, dynamic> lastError) => {
      'phase': 'error',
      'sessionEnded': false,
      'canStop': false,
      'stopState': 'none',
      'stopTargetKind': null,
      'activeWorks': <Object?>[],
      'lastError': lastError,
      'apiRetry': null,
    };

/// The control patch the bridge pushes with a mid-turn failure: the turn is
/// alive (phase "running"), the attempt that just failed is not.
Map<String, dynamic> _runningControl(Map<String, dynamic> lastError) => {
      'phase': 'running',
      'sessionEnded': false,
      'canStop': true,
      'stopState': 'stoppable',
      'stopTargetKind': 'primaryTurn',
      'activeWorks': <Object?>[
        {'kind': 'primaryTurn', 'foregroundExecutionId': 't1', 'startedAt': 1}
      ],
      'lastError': lastError,
      'apiRetry': null,
    };

Map<String, dynamic> _okControl() => {
      'phase': 'completedSuccess',
      'sessionEnded': false,
      'canStop': false,
      'stopState': 'none',
      'stopTargetKind': null,
      'activeWorks': <Object?>[],
      'lastError': null,
      'apiRetry': null,
    };

Future<_RecordingTransport> _mount(
    WidgetTester t, Map<String, dynamic> control) async {
  t.view.physicalSize = const Size(1170, 2532);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  final tr = _RecordingTransport();
  await t.pumpWidget(ProviderScope(
    overrides: [
      demoSessionsIndexOverride,
      localeProvider.overrideWith((_) => const Locale('en')),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      modelCatalogProvider.overrideWithValue(const ModelCatalog(
          [ProviderOption('deepseek', 'DeepSeek')], [
        ModelOption('deepseek', 'deepseek-v3.2', 'DeepSeek V3.2 Chat',
            thoughtLevels: ['Off', 'Low', 'High'],
            thoughtValues: ['off', 'low', 'high'],
            defaultThought: 'low')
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
  tr.onFrame!(
      'sub1',
      ConversationFrame.snapshot(
          ConversationSnapshot(
              seq: 1,
              rows: RowsWindow(window: _rows(), totalCount: 2, firstRowId: 1),
              rest: {'revision': 9, 'control': control}),
          toSeq: 1));
  for (var i = 0; i < 8; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
  return tr;
}

/// Republish the projection with a new control block. A snapshot, because what
/// this test is about is what the banner does with a control, not how the
/// transport frames it.
void _pushControl(
    _RecordingTransport tr, int seq, Map<String, dynamic> control) {
  tr.onFrame!(
      'sub1',
      ConversationFrame.snapshot(
          ConversationSnapshot(
              seq: seq,
              rows: RowsWindow(window: _rows(), totalCount: 2, firstRowId: 1),
              rest: {'revision': 9, 'control': control}),
          toSeq: seq));
}

Finder _banner() => find.byKey(const Key('turn-provider-error'));

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('the banner shows the failed turn\'s own line and a live retry',
      (t) async {
    // The engine's default code when it has none, and a single-line body: the
    // shape the bridge emits for the common provider failure.
    final tr = await _mount(
        t,
        _errorControl(_lastError(
            kind: 'failed', body: 'stream closed before the first token')));

    expect(_banner(), findsOneWidget);
    expect(
        find.descendant(
            of: _banner(),
            matching: find.text('stream closed before the first token')),
        findsOneWidget);

    // The retry affordance is on the banner and it is wired, not a shell.
    final retry = find.byKey(const Key('chat-error-retry'));
    expect(retry, findsOneWidget);
    expect(t.widget<IconButton>(retry).onPressed, isNotNull);
    await t.tap(retry);
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final sent = tr.sent.where((c) => c.$1 == 'retryTurn').toList();
    expect(sent, hasLength(1));
    expect(sent.single.$3['target'], {'rowId': 1, 'entityId': 'e1'});
    expect(t.takeException(), isNull);
  });

  testWidgets('a multi-line body keeps its first line on the banner and the '
      'rest behind Details', (t) async {
    const body = 'upstream returned 503\n{"error":"overloaded","retry":true}';
    await _mount(t, _errorControl(_lastError(kind: 'failed', body: body)));

    // The bridge's split, on screen: one line in the banner, no wrapping.
    final line = find.descendant(
        of: _banner(), matching: find.text('upstream returned 503'));
    expect(line, findsOneWidget);
    expect(t.widget<Text>(line).maxLines, 1);
    // The whole body is not printed as the summary.
    expect(find.descendant(of: _banner(), matching: find.text(body)),
        findsNothing);

    // ...it is reachable, verbatim, behind Details.
    final details = find.byKey(const Key('chat-error-details'));
    expect(details, findsOneWidget);
    await t.tap(details);
    await t.pumpAndSettle();
    expect(find.textContaining('"overloaded"'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('a mapped engine kind words the line from the table and keeps '
      'the provider body behind Details', (t) async {
    // auth -> code 1006. The user sees the pane's own line; the provider's
    // words stay in the payload's detail rather than in the summary.
    const provider = 'provider said: invalid api key\nsecond line of the body';
    await _mount(t,
        _errorControl(_lastError(kind: 'auth', body: provider, permanent: true)));

    expect(_banner(), findsOneWidget);
    expect(
        find.descendant(
            of: _banner(),
            matching: find.text(
                'Your login session has expired. Please sign in again.')),
        findsOneWidget);
    expect(
        find.descendant(
            of: _banner(),
            matching: find.text('provider said: invalid api key')),
        findsNothing);

    await t.tap(find.byKey(const Key('chat-error-details')));
    await t.pumpAndSettle();
    expect(find.textContaining('second line of the body'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('a turn that did not fail shows no banner and no retry',
      (t) async {
    await _mount(t, _okControl());
    expect(_banner(), findsNothing);
    expect(find.byKey(const Key('chat-error-retry')), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('a failure raised mid-turn shows the banner while the turn is '
      'still running', (t) async {
    // phase "running" is what the bridge publishes with a model.error: the
    // turn is alive, the attempt that just failed is not. The reference derives
    // the composer error from control.lastError alone (SessionPane.tsx); gating
    // it on phase hid every mid-turn failure, and cleared the banner on the
    // next routine patch.
    await _mount(t,
        _runningControl(_lastError(kind: 'overloaded', body: 'upstream returned 529')));
    expect(_banner(), findsOneWidget);
    expect(
        find.descendant(
            of: _banner(), matching: find.text('upstream returned 529')),
        findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('a dismissed error stays dismissed across routine patches, and '
      'a different error still shows', (t) async {
    final tr = await _mount(
        t, _errorControl(_lastError(kind: 'failed', body: 'upstream returned 503')));
    expect(_banner(), findsOneWidget);
    await t.tap(find.byKey(const Key('chat-error-dismiss')));
    await t.pumpAndSettle();
    expect(_banner(), findsNothing);

    // The patch that follows a dismissal: the same failure carried forward.
    _pushControl(tr, 2,
        _runningControl(_lastError(kind: 'failed', body: 'upstream returned 503')));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(_banner(), findsNothing,
        reason: 'a dismissed error must not come back on a routine patch');

    // ...but a new failure is a new banner.
    _pushControl(tr, 3,
        _errorControl(_lastError(kind: 'failed', body: 'upstream returned 500')));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(_banner(), findsOneWidget);
    expect(
        find.descendant(
            of: _banner(), matching: find.text('upstream returned 500')),
        findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('a mid-turn failure explains itself without offering to retry a '
      'turn that is still running', (t) async {
    await _mount(t,
        _runningControl(_lastError(kind: 'overloaded', body: 'upstream returned 529')));
    expect(_banner(), findsOneWidget, reason: 'the reason is still worth showing');
    // The turn is alive: retrying it would start a second one, so the
    // affordance is there but dead rather than absent (it still announces
    // itself to a screen reader as unavailable).
    final retry = find.byKey(const Key('chat-error-retry'));
    expect(retry, findsOneWidget);
    expect(t.widget<IconButton>(retry).onPressed, isNull,
        reason: 'a live retry against a running turn is a double-run button');
    expect(t.takeException(), isNull);
  });

  testWidgets('a turn that ended in error keeps its live retry', (t) async {
    // The other direction, so this cannot be fixed by disabling the button
    // everywhere: once the turn is over, the retry is exactly what the user
    // needs and it must be pressable.
    await _mount(
        t, _errorControl(_lastError(kind: 'failed', body: 'upstream returned 503')));
    expect(_banner(), findsOneWidget);
    final retry = find.byKey(const Key('chat-error-retry'));
    expect(retry, findsOneWidget);
    expect(t.widget<IconButton>(retry).onPressed, isNotNull);
    expect(t.takeException(), isNull);
  });
}
