// The app's own path for a reply that carries a ::visualize reference.
//
// This is the end-to-end case: the real router, the real SessionScreen and its
// own rowBuilder and assistantTextBuilder, a real conversation frame carrying a
// reply with a reference in it, and a host transport connected the way the app
// connects one in production. The pane's gen_ui_card_test proves the projection
// function; this proves the app calls it, which is the two lines of wiring that
// would otherwise be built and unreachable.
//
// The card's own content needs a WebView, which the test VM has none of, so the
// platform is faked through webview_flutter's own seam
// (support/fake_webview_platform.dart): `WebViewPlatform.instance`, not a field
// added to any production type. With it the card mounts in its content state,
// which is what the golden below is a picture of.
//
// The finder cases stay finder cases: the golden is the picture, and a picture
// alone would not say which widget was mounted or that the marker was gone.
import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:intl/date_symbol_data_local.dart'
    show initializeDateFormatting;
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
    show GenUiCard, TimelineScrollMemory;
import 'package:reev_state/reev_state.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart' show ReevRowClock;
import 'package:webview_flutter_platform_interface/webview_flutter_platform_interface.dart'
    show WebViewPlatform;

import 'support.dart';
import 'support/fake_webview_platform.dart';
import 'support/test_sessions_index.dart';

/// The host transport, as far as this test needs one: a non-null HostRpc is
/// what makes SessionScreen build a GenUiHost at all (session_screen.dart's
/// _genUiHost returns null without one), and the card asks it for the document
/// on mount. The answer is the hub's own shape for `host/gen-ui/readDocument`
/// (app/lib/shell/gen_ui_host.dart: readDocument reads `path` and `html` out of
/// the result), so the card reaches its content state; every other method
/// resolves to null, which is what an absent widget state looks like.
/// One fixed instant, so the reply's time label is the same on every run.
DateTime _pinnedClock() => DateTime(2026, 1, 1, 21, 33);

HostRpc _hostRpc() => (String method, Map<String, dynamic> params) async {
      if (method == 'host/gen-ui/readDocument') {
        return <String, Object?>{
          'path': '/w/chart.html',
          'html': '<p>Chart</p>',
        };
      }
      return null;
    };

List<Row> _rows(String reply) => [
      {'rowId': 1, 'kind': 'turnHeader', 'turnIndex': 1, 'turnId': 't1'},
      {
        'rowId': 2,
        'kind': 'userInput',
        'origin': 'realUser',
        'text': 'draw me the chart',
        'turnId': 't1'
      },
      {'rowId': 3, 'kind': 'assistantText', 'text': reply, 'turnId': 't1'},
    ];

void main() {
  setUpAll(loadReevTestFonts);
  // One fake for the file: webview_flutter refuses a null instance, and the
  // platform is process-wide, so it is registered once rather than per case.
  final webView = FakeWebViewPlatform();
  setUpAll(() => WebViewPlatform.instance = webView);
  setUpAll(() async => initializeDateFormatting());
  setUp(TimelineScrollMemory.shared.clear);

  Future<FakeTransport> mount(WidgetTester t, String reply) async {
    t.view.physicalSize = const Size(390 * 2, 844 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final tr = FakeTransport();
    await t.pumpWidget(ProviderScope(
      overrides: [
        demoSessionsIndexOverride,
        // The seam under test: without this override the screen's _genUiHost()
        // is null and the reply is plain markdown, which is the state this test
        // exists to tell apart from the wired one.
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
        data: const MediaQueryData(
            size: Size(390, 844), disableAnimations: true),
        child: ReevRowClock(
            now: _pinnedClock,
            child: ReevApp(
                router: buildRouter(initialLocation: Routes.session('s1')))),
      ),
    ));
    for (var i = 0; i < 3; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    final rows = _rows(reply);
    tr.onFrame!(
        'sub1',
        ConversationFrame.snapshot(
            ConversationSnapshot(
                seq: 1,
                rows: RowsWindow(
                    window: rows, totalCount: rows.length, firstRowId: 1),
                rest: {'revision': 7}),
            toSeq: 1));
    for (var i = 0; i < 6; i++) {
      await t.pump(const Duration(milliseconds: 150));
    }
    return tr;
  }

  testWidgets('a reply with a reference draws the card where the marker was',
      (t) async {
    await mount(
        t,
        'Here is the chart.\n\n'
        '::visualize{"path":"/w/chart.html","title":"Chart"}');
    expect(find.byType(GenUiCard), findsOneWidget,
        reason: 'the app draws its own assistant text, so the projection has '
            'to run in its builder; a card here means the wiring is live');
    expect(find.textContaining('::visualize'), findsNothing,
        reason: 'the marker is replaced by the card, not left beside it');
    expect(find.textContaining('Here is the chart.'), findsOneWidget,
        reason: 'the text around the reference still renders as the reply');
  });

  testWidgets('the app path draws the card, and the picture is the proof',
      (t) async {
    // The row's closing condition: an image of the card drawn by the real
    // conversation surface, in its content state. The webview body is the fake's
    // flat rectangle; everything around it is the app's own reply row.
    webView.loaded.clear();
    await mount(t,
        'Here is the chart.\n\n'
        '::visualize{"path":"/w/chart.html","title":"Chart"}');
    expect(webView.loaded, isNotEmpty,
        reason: 'the card asked the platform for its document, so this is the '
            'content state and not the error state');
    await expectLater(
      find.byType(GenUiCard),
      matchesGoldenFile('goldens/gen_ui_reply_card_390x844.png'),
    );
  });

  testWidgets('a reference with no usable path draws its status, not the marker',
      (t) async {
    await mount(t, '::visualize{"path":""}');
    expect(find.byKey(const Key('gen-ui-invalid')), findsOneWidget,
        reason: 'a recognised directive that cannot be drawn gets the status '
            'surface the reference draws at GenUiMessageResponse.tsx:60-77');
    expect(find.byType(GenUiCard), findsNothing);
    // The notice's own sentence names the directive syntax, so the absence to
    // assert is the raw marker line itself.
    expect(find.text('::visualize{"path":""}'), findsNothing,
        reason: 'the marker is replaced by the notice, not left beside it');
  });
}
