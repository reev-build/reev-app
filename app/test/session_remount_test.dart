// Leaving a chat and coming back: does the returning screen re-attach, and does
// the run's output survive the round trip?
//
// The hub does not cancel a run when the last subscriber detaches, and a fresh
// repository subscribes again with no watermark and gets the full snapshot
// (packages/reev_state/test/conversation_reopen_test.dart). This is the same
// property one level up, through the real screen and the real controller: if it
// holds here too, the pane is not what makes a running agent look disconnected.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

class _Transport implements ConversationTransport {
  int subscribeCalls = 0;
  final List<String> unsubscribed = [];
  final List<bool> forceSnapshotCalls = [];
  void Function(String, ConversationFrame)? onFrame;

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subscribeCalls++;
    forceSnapshotCalls.add(forceSnapshot);
    this.onFrame = onFrame;
    return SubscribeAck('sub$subscribeCalls');
  }

  @override
  Future<void> unsubscribe(String id) async => unsubscribed.add(id);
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
  Future<String> uploadAttachment(
          String id, String n, void Function(double) p) async =>
      'r';
}

Row _userRow(int id) => {
      'rowId': id,
      'kind': 'userInput',
      'origin': 'realUser',
      'turnId': 't1'
    };
Row _asstRow(int id, String text) => {
      'rowId': id,
      'kind': 'assistantText',
      'text': text,
      'turnId': 't1'
    };

ConversationSnapshot _snap(int seq, List<Row> rows) => ConversationSnapshot(
      seq: seq,
      rows: RowsWindow(
          window: rows,
          totalCount: rows.length,
          firstRowId: rowId(rows.first)),
    );

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('a chat that is left and re-entered re-subscribes and shows the '
      'run output that landed while it was gone', (t) async {
    final transport = _Transport();
    final c = ProviderContainer(overrides: [
      conversationTransportProvider.overrideWithValue(transport),
      composerPortProvider.overrideWithValue(_Port()),
    ]);
    addTearDown(c.dispose);

    Widget app(Widget home) => UncontrolledProviderScope(
          container: c,
          child: MaterialApp(
            theme: ReevTheme.zaiDark(),
            locale: const Locale('en'),
            supportedLocales: AppL10n.supportedLocales,
            localizationsDelegates: AppL10n.delegates,
            builder: (ctx, child) => MediaQuery(
                data: MediaQuery.of(ctx).copyWith(disableAnimations: true),
                child: child!),
            home: home,
          ),
        );

    // First mount, and a run in flight.
    await t.pumpWidget(app(const SessionScreen(sessionId: 's1')));
    await t.pump();
    expect(transport.subscribeCalls, 1);
    transport.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            _snap(5, [_userRow(1), _asstRow(2, 'the run is working')]),
            toSeq: 5,
            delivery: 'initial'));
    await t.pump();
    expect(find.text('the run is working'), findsOneWidget);

    // Leave the chat: the screen is disposed, the provider closes the repo.
    await t.pumpWidget(app(const Scaffold(body: SizedBox())));
    await t.pump();
    expect(transport.unsubscribed, isNotEmpty,
        reason: 'leaving releases the subscription and nothing else');
    expect(transport.subscribeCalls, 1,
        reason: 'leaving must not restart or re-subscribe anything');

    // The run finished while nobody was watching. Come back.
    await t.pumpWidget(app(const SessionScreen(sessionId: 's1')));
    await t.pump();
    expect(transport.subscribeCalls, 2, reason: 'the returning screen re-attaches');
    expect(transport.forceSnapshotCalls.last, isFalse,
        reason: 'a fresh controller has no watermark, so it asks for a snapshot');
    expect(c.read(conversationProvider('s1')).status, ConversationStatus.live,
        reason: 'the returning chat is live, not disconnected');

    transport.onFrame!(
        'sub2',
        ConversationFrame.snapshot(
            _snap(9, [
              _userRow(1),
              _asstRow(2, 'the run is working'),
              _asstRow(3, 'the run finished while you were away'),
            ]),
            toSeq: 9,
            delivery: 'initial'));
    await t.pump();
    expect(find.text('the run finished while you were away'), findsOneWidget,
        reason: 'the output produced during the gap is on screen');

    await t.pumpWidget(const SizedBox());
    c.dispose();
    await t.pump();
    expect(t.takeException(), isNull);
  });
}
