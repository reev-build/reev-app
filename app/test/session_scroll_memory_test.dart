// Row 88, at the level that counts: a real session screen, scrolled away from
// the newest row, left, and reopened. The reference restores each session's
// reading position (ConversationTimeline.tsx:1379-1404, chatSessionScrollMemory.ts
// @82a618d4); the pane-level test proves the mechanism, this proves the wiring
// from the screen's session id through SessionPane to the timeline.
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
  void Function(String, ConversationFrame)? onFrame;

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    subscribeCalls++;
    this.onFrame = onFrame;
    return SubscribeAck('sub$subscribeCalls');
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
  Future<String> uploadAttachment(
          String id, String n, void Function(double) p) async =>
      'r';
}

Row _asstRow(int id, String text) => {
      'rowId': id,
      'kind': 'assistantText',
      'text': text,
      'turnId': 't1'
    };

ConversationSnapshot _snap(int seq, List<Row> rows) => ConversationSnapshot(
      seq: seq,
      rows: RowsWindow(
          window: rows, totalCount: rows.length, firstRowId: rowId(rows.first)),
    );

List<Row> _longConversation() => [
      for (var i = 0; i < 30; i++)
        _asstRow(
            i + 1,
            'message number $i: a paragraph long enough to take up real '
                'vertical space in the transcript, repeated so the list can '
                'actually scroll.'),
    ];

void main() {
  // The reading position is process-wide, so one test's scroll offset would
  // be the next test's starting point. Start every test from the top.
  setUp(() => TimelineScrollMemory.shared.clear());
  setUpAll(loadReevTestFonts);

  testWidgets('reopening a session comes back to the row he was reading',
      (t) async {
    t.view.physicalSize = const Size(390, 844);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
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

    ScrollableState timeline(WidgetTester t) => t.state<ScrollableState>(
        find
            .descendant(
                of: find.byKey(const Key('timeline')),
                matching: find.byType(Scrollable))
            .first);

    Future<void> mount(String id, List<Row> rows) async {
      await t.pumpWidget(app(SessionScreen(sessionId: id)));
      await t.pump();
      transport.onFrame!(
          'sub${transport.subscribeCalls}',
          ConversationFrame.snapshot(_snap(transport.subscribeCalls, rows),
              toSeq: transport.subscribeCalls, delivery: 'initial'));
      await t.pump();
      // The restore waits for the rows to be laid out, then retries a few frames;
      // give it those frames the way a real reopen would.
      for (var i = 0; i < 10; i++) {
        await t.pump(const Duration(milliseconds: 50));
      }
    }

    // Session s1, read halfway up its history.
    await mount('s1', _longConversation());
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, 700));
    await t.pump(const Duration(milliseconds: 400));
    final readAt = timeline(t).position.pixels;
    expect(readAt, greaterThan(100),
        reason: 'the drag has to leave the newest row or the case is not covered');

    // Leave, look at another session, come back to s1.
    await t.pumpWidget(app(const Scaffold(body: SizedBox())));
    await t.pump();
    await mount('s2', [_asstRow(1, 'a different conversation')]);
    expect(timeline(t).position.pixels, 0,
        reason: 'a session with no memory opens on the newest row');
    await t.pumpWidget(app(const Scaffold(body: SizedBox())));
    await t.pump();
    await mount('s1', _longConversation());
    await t.pump(const Duration(milliseconds: 400));

    expect(timeline(t).position.pixels, closeTo(readAt, 1.0),
        reason: 'reopening s1 must restore where he was reading');
  });
}
