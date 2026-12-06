// A retry is offered only where the engine says a retry could help.
//
// The engine stamps errorRetryable / errorPermanent on turn.error and
// v4_bridge.rs forwards both inside control.lastError, but nothing on the app
// side read them: PaneUiError has no field for either, the controller ignored
// them, and ChatErrorBanner.retryDisabled had no call site in the tree. So a
// permanent failure - billing/402 and model_not_found/404 are permanent and
// non-retryable by the engine's own test (types.rs:261-266), and auth arrives
// permanent - drew a live Retry that re-ran the identical failing request. That
// is worse than no button: it invites the user to press something that cannot
// work.
//
// These tests hold both directions of the rule, and they fail if the screen
// stops passing retryDisabled (case 2 finds a live Retry) or if the controller
// stops reading the flags (case 2 and case 3 both move).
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

Finder _banner() => find.byKey(const Key('turn-provider-error'));

void main() {
  setUpAll(loadReevTestFonts);

  Finder retry() => find.byKey(const Key('chat-error-retry'));

  testWidgets('a retryable failure offers a live retry that sends retryTurn',
      (t) async {
    final tr = await _mount(
        t,
        _errorControl(_lastError(
            kind: 'rate_limited',
            body: 'upstream said 429',
            retryable: true,
            permanent: false)));

    expect(_banner(), findsOneWidget);
    expect(retry(), findsOneWidget);
    expect(t.widget<IconButton>(retry()).onPressed, isNotNull);

    await t.tap(retry());
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final sent = tr.sent.where((c) => c.$1 == 'retryTurn').toList();
    expect(sent, hasLength(1));
    expect(sent.single.$3['target'], {'rowId': 1, 'entityId': 'e1'});
    expect(t.takeException(), isNull);
  });

  testWidgets('a non-retryable permanent failure offers no live retry',
      (t) async {
    // model_not_found is permanent and non-retryable in the engine's table.
    final tr = await _mount(
        t,
        _errorControl(_lastError(
            kind: 'model_not_found',
            body: 'the model is not available for this key',
            retryable: false,
            permanent: true)));

    // The failure is still reported - the user must see why the turn stopped.
    expect(_banner(), findsOneWidget);
    expect(
        find.descendant(
            of: _banner(),
            matching: find.text('the model is not available for this key')),
        findsOneWidget);

    // The affordance is there but dead: pressing it sends nothing, because the
    // engine said a retry cannot fix this.
    expect(retry(), findsOneWidget);
    expect(t.widget<IconButton>(retry()).onPressed, isNull);
    await t.tap(retry());
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(tr.sent.where((c) => c.$1 == 'retryTurn'), isEmpty);
    expect(t.takeException(), isNull);
  });

  testWidgets('a payload without the flags keeps the retry live', (t) async {
    // An older hub, or a path that does not stamp them. Absence is not a claim
    // that retrying is useless, so the banner behaves exactly as it did before
    // the flags were read.
    final last = _lastError(kind: 'failed', body: 'stream closed');
    last.remove('retryable');
    last.remove('permanent');
    final tr = await _mount(t, _errorControl(last));

    expect(_banner(), findsOneWidget);
    expect(t.widget<IconButton>(retry()).onPressed, isNotNull);
    await t.tap(retry());
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(tr.sent.where((c) => c.$1 == 'retryTurn'), hasLength(1));
    expect(t.takeException(), isNull);
  });
}
