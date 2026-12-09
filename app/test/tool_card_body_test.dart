// The app's own tool card: is its body there, and does a tap on the header
// toggle it?
//
// The app draws a tool row with reev_tool_cards' ToolCard through its own
// registry (session_screen.dart:133, :879, :1019-1024). The pane harness cannot
// mount that card without carrying the app's registry, so this is an app test:
// the real router, the real SessionScreen and its own rowBuilder, and a frame
// carrying a Bash call whose output is real, non-empty text.
//
// What the code says should happen, so the assertions can be read against it:
// hasBody is true for an execute body (spec.dart:727), the only tap target is
// the header InkWell and it is live when hasBody (widgets.dart:496), and the
// default open state is autoOpen || failed (widgets.dart:201-202) - which for a
// card with a body is closed. So the body is off screen until the header is
// tapped, and the closed header is what carries the command it ran
// (widgets.dart:294 keeps the secondary text while the card is closed).
import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart' show initializeDateFormatting;
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart'
    show TimelineScrollMemory;
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart' show ReevRowClock;
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import 'support.dart';
import 'support/test_sessions_index.dart';

DateTime _pinnedClock() => DateTime(2026, 1, 1, 21, 33);

/// SessionScreen builds a GenUiHost and asks the host for other things only when
/// a transport exists; nothing here needs an answer, so every method resolves to
/// null and the row under test is unaffected.
HostRpc _hostRpc() => (String method, Map<String, dynamic> params) async => null;

/// Real, non-empty output: a card with no body has nothing to open, and a
/// fixture with an empty one would be testing the absence of the thing.
const String kBodyText = 'the body of the card';

List<Row> _rows() => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'run it',
        'turnId': 't1'
      },
      {
        'rowId': 3,
        'kind': 'toolCall',
        'toolName': 'Bash',
        'status': 'success',
        'inputText': '{"command":"echo hi"}',
        // The app reads the body from output.text (reev_tool_cards
        // model.dart:379, `outputText: _str(out?['text'])`).
        'output': {'text': kBodyText},
        'turnId': 't1',
      },
      {'rowId': 4, 'kind': 'assistantText', 'text': 'done', 'turnId': 't1'},
    ];

void main() {
  setUpAll(loadReevTestFonts);
  setUpAll(() async => initializeDateFormatting());
  setUp(TimelineScrollMemory.shared.clear);

  Future<void> mount(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        demoSessionsIndexOverride,
        hostRpcProvider.overrideWithValue(_hostRpc()),
        sessionClockProvider.overrideWithValue(_pinnedClock),
        localeProvider.overrideWith((_) => const Locale('en')),
        themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
        conversationTransportProvider.overrideWithValue(tr),
        composerPortProvider.overrideWithValue(FakePort()),
        activeComposerBaseProvider.overrideWith((_) => (
              workspace: const WorkspaceKey('/w'),
              scope: const ComposerScope('ns', 'host', 'p')
            )),
      ],
      child: MediaQuery(
        data:
            const MediaQueryData(size: Size(390, 844), disableAnimations: true),
        child: ReevRowClock(
            now: _pinnedClock,
            child: ReevApp(
                router: buildRouter(initialLocation: Routes.session('s1')))),
      ),
    ));
    for (var i = 0; i < 3; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final rows = _rows();
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(
                    window: rows, totalCount: rows.length, firstRowId: 1),
                rest: {'revision': 7}),
            toSeq: 1));
    for (var i = 0; i < 8; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    // The turn's tool call sits inside the "Worked for" group, which is
    // collapsed once the turn completes, so the card is not mounted until the
    // group is opened - the same two taps the reader makes on a phone.
    await t.tap(find.textContaining('Worked'));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
  }

  testWidgets('the card carries a body, and its header toggles it', (t) async {
    await mount(t);

    // The card is the app's own: reev_tool_cards' ToolCard, built by the
    // screen's registry.
    final card = t.widget<tc.ToolCard>(find.byType(tc.ToolCard));
    expect(card.spec.hasBody, isTrue,
        reason: 'the fixture has to give the card a body, or the tap has '
            'nothing to open and the test proves nothing');

    // widgets.dart:201-202: a card with a body starts closed, so the body is
    // off screen before anything is tapped.
    expect(find.text(kBodyText), findsNothing,
        reason: 'a card with a body starts closed');

    // ...and the closed header is what says what ran: the kind label and the
    // command, which is the whole point of the one-line row.
    expect(find.text('Terminal'), findsOneWidget);
    expect(find.textContaining('echo hi'), findsOneWidget,
        reason: 'the closed header carries the command it ran');

    // The header is the only tap target (widgets.dart:496).
    await t.tap(find.text('Terminal'));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(find.text(kBodyText), findsOneWidget,
        reason: 'the header tap opens the card');

    await t.tap(find.text('Terminal'));
    for (var i = 0; i < 4; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    expect(find.text(kBodyText), findsNothing,
        reason: 'and the second tap closes it again');
  });

}
