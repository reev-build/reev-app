// A failed turn must offer a retry on the screen.
//
// Device finding: online, a turn that failed gave the user no way to retry it
// anywhere. The banner's Retry branch is dead in production (the only call site
// passes onDismiss alone) and the reference never fills that prop either: its
// retry is a message-level action (ConversationRowView.tsx:1722-1725 @82a618d4, supplied by
// SessionPane.tsx:5989 @82a618d4). Our bridge deletes the failed assistant row, so the
// row that survives the turn is the user's own query - and row_view already
// draws "Failed" plus `retry-send-<id>` for a UserInputRow in
// SendStatus.failed. Nothing ever set that status, so the button never existed.
//
// The wire type matters as much as the button: the host resolves a retry
// target by numeric row id (engine_executor resolve_row reads /target/rowId as
// u64), so a string row id is refused as proto.invalidPayload before the
// engine sees the turn.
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

  // Subscription is stubbed so the test owns the frames; the command path stays
  // the real one (the screen only wires retryTurnFn for this transport type).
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
      {'rowId': 1, 'entityId': 'e1', 'kind': 'userInput', 'origin': 'realUser', 'text': 'list the files in this project', 'turnId': 't1'},
      {'rowId': 2, 'entityId': 'e2', 'kind': 'toolCall', 'toolCallId': 'tc1', 'toolName': 'Bash', 'status': 'success', 'input': {'command': 'ls'}, 'turnId': 't1'},
    ];

Map<String, dynamic> _control({required bool failed}) => {
      'phase': failed ? 'error' : 'idle',
      'canStop': false,
      if (failed)
        'lastError': {
          'kind': 'bad_request',
          'message': 'The request parameters are invalid.',
          'detail': '[{"error":{"code":400,"message":"schema at top-level requires unspecified property title","status":"INVALID_ARGUMENT"}}]',
          'retryable': true,
          'permanent': false,
          'turnId': 't1',
        },
    };

Future<_RecordingTransport> _mount(WidgetTester t, {required bool failed}) async {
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
  // The transport subscribes itself; the screen's own repository hands frames
  // through the provider, so drive the snapshot through the provider instead.
  tr.onFrame!('sub1',
      ConversationFrame.snapshot(
          ConversationSnapshot(
              seq: 1,
              rows: RowsWindow(window: _rows(), totalCount: 2, firstRowId: 1),
              rest: {'revision': 9, 'control': _control(failed: failed)}),
          toSeq: 1));
  for (var i = 0; i < 8; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
  return tr;
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a failed turn offers a retry on the screen', (t) async {
    await _mount(t, failed: true);
    expect(find.byKey(const Key('turn-provider-error')), findsOneWidget);
    // Icon-only: the word stays as the tooltip and the semantics label.
    expect(find.byKey(const Key('chat-error-retry')), findsOneWidget);
    expect(find.byTooltip('Retry'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('a turn that did not fail shows no retry', (t) async {
    await _mount(t, failed: false);
    expect(find.byKey(const Key('turn-provider-error')), findsNothing);
    expect(find.byKey(const Key('chat-error-retry')), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('the retry sends retryTurn with a numeric row id', (t) async {
    final tr = await _mount(t, failed: true);
    await t.tap(find.byKey(const Key('chat-error-retry')));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final retry = tr.sent.where((c) => c.$1 == 'retryTurn').toList();
    expect(retry, hasLength(1));
    expect(retry.single.$3['target'],
        {'rowId': 1, 'entityId': 'e1'});
    expect(t.takeException(), isNull);
  });
}
