// Tapping another chat in the sidebar must enter that chat.
//
// Device report 22:07 Dec 5: from inside a chat, tapping a different chat in
// the sidebar did nothing; the only way in was to open a new empty task first,
// which builds a fresh screen. The route is one pattern ('/session/:id') and its
// builder returns SessionScreen(sessionId: id) with no key, while the screen
// builds its controller in initState and has no didUpdateWidget - so the State
// is reused with the new id and the controller inside it keeps the old session.
//
// Observed through the transport: the screen subscribes to the session it is
// actually driving. If switching works, the second chat is subscribed to.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'support/test_sessions_index.dart';

class _T extends ReevWsConversationTransport {
  _T()
      : super(ReevWsClient(
          ReevWsConfig(
              uri: Uri.parse('wss://example.invalid/ws'),
              token: 't',
              clientId: 'c'),
          connector: (uri, headers) => throw StateError('offline'),
        ));
  final subscribed = <String>[];
  final frames = <String, void Function(String, ConversationFrame)>{};
  void push(String sid, String text) {
    frames[sid]?.call('sub-$sid',
        ConversationFrame.snapshot(
          ConversationSnapshot(
              seq: 1,
              rows: RowsWindow(window: [
                {
                  'rowId': 1,
                  'entityId': 'e1',
                  'kind': 'userInput',
                  'origin': 'realUser',
                  'text': text,
                  'turnId': 't1'
                }
              ], totalCount: 1, firstRowId: 1),
              rest: {'revision': 9, 'control': {'phase': 'idle', 'canStop': false}}),
          toSeq: 1,
        ));
  }
  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
    String? baseLogEpoch,
    bool checkBase = true,
  }) async =>
      CommandAckResult(commandId ?? 'c', 'accepted', baseRevision ?? 1);
  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subscribed.add(sessionId);
    frames[sessionId] = onFrame;
    return SubscribeAck('sub-$sessionId');
  }
  final unsubscribed = <String>[];
  @override
  Future<void> unsubscribe(String id) async {
    unsubscribed.add(id);
  }
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async => [];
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

Future<(dynamic, dynamic)> _boot(WidgetTester t) async {
  t.view.physicalSize = const Size(1170, 2532);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  final tr = _T();
  final router = buildRouter(initialLocation: Routes.session('a'));
  await t.pumpWidget(ProviderScope(
    overrides: [
      demoSessionsIndexOverride,
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('mobile', 'host', null),
          )),
    ],
    child: ReevApp(router: router),
  ));
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
  return (tr, router);
}

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('switching chats drives the chat that was tapped', (t) async {
    final (tr, router) = await _boot(t);
    expect(tr.subscribed, contains('a'), reason: 'the first chat is driven');
    router.go(Routes.session('b'));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(tr.subscribed, contains('b'),
        reason: 'the tapped chat must be subscribed to, not the one we left');
    // Subscribing is not the same as showing it: give each session its own
    // transcript and check which one is on screen.
    tr.push('b', 'B CHAT CONTENT');
    tr.push('a', 'A CHAT CONTENT');
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final bCount = find.text('B CHAT CONTENT').evaluate().length;
    final aCount = find.text('A CHAT CONTENT').evaluate().length;
    print('SWITCH b=$bCount a=$aCount subscribed=\${tr.subscribed}');
    expect(bCount, 1, reason: 'the tapped chat must be the one rendered');
    expect(aCount, 0, reason: 'the chat we left must not be rendered');
    // The chat we left must also stop holding its subscription: if its
    // controller survives the switch it keeps a socket open, which is a leak
    // on top of the navigation bug.
    expect(tr.unsubscribed, contains('sub-a'),
        reason: 'the chat we left must release its subscription');
    expect(t.takeException(), isNull);
  });

  // Kept deliberately: this is the assertion that passed on head while the
  // pane drew the wrong chat. It proves the transport was asked for the right
  // session, and nothing about what is on screen - do not read it as the
  // switch working.
  testWidgets('a switch subscribes the tapped chat (this is not proof it shows)',
      (t) async {
    final (tr, router) = await _boot(t);
    expect(tr.subscribed, contains('a'), reason: 'the first chat is driven');
    router.go(Routes.session('b'));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(tr.subscribed, contains('b'));
    expect(t.takeException(), isNull);
  });
}
