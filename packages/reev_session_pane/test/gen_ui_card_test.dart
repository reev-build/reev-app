// GenUiCard: content / error / offline states against a fake host and a
// fake WebView (no platform WebView in tests), plus the row projection of
// pending/invalid directives and the confirm sheets.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/group_open_memo.dart';

class _FakeHost implements GenUiHost {
  _FakeHost({this.online = true}) : fragment = '<div>app</div>';
  final String fragment;
  @override
  final bool online;
  int reads = 0;
  Object? error;
  final List<String> followUps = [];
  final List<String> opened = [];
  final List<GenUiWidgetState> saved = [];
  @override
  Future<({String path, String html})> readDocument(
      GenUiStateTarget target) async {
    reads++;
    if (error != null) throw error!;
    return (path: target.path, html: fragment);
  }

  @override
  Future<Object?> getState(GenUiStateTarget target) async => null;
  @override
  Future<void> setState(GenUiStateTarget target, GenUiWidgetState state) async =>
      saved.add(state);
  @override
  Stream<GenUiWidgetState?> onStateChanged(GenUiStateTarget target) =>
      const Stream.empty();
  @override
  bool get canSendFollowUp => true;
  @override
  Future<void> sendFollowUp(
      GenUiStateTarget target, String prompt, String? title) async =>
      followUps.add(prompt);
  @override
  Future<void> openExternal(String url) async => opened.add(url);
}

class _FakeWebView extends GenUiWebViewHandle {
  final List<String> js = [];
  bool disposed = false;
  @override
  Widget build(BuildContext context) =>
      Container(key: const Key('fake-webview'), height: 200, color: const Color(0xFF00FF00));
  @override
  void runJavaScript(String statement) => js.add(statement);
  @override
  void dispose() => disposed = true;
}

Widget _app(Widget child, {bool rtl = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: Center(child: SizedBox(width: 380, child: child))),
    );

GenUiCard _card(_FakeHost host) => GenUiCard(
      reference: const GenUiReference(path: '/w/chart.html', title: 'Chart'),
      target: const GenUiStateTarget(
          workspacePath: '/w', sessionId: 's1', path: '/w/chart.html'),
      host: host,
      webViewFactory: ({required html, required onGuestMessage, required onCrash, required onTouch, required onNavigationBlocked}) =>
          _FakeWebView(),
    );

void main() {
  testWidgets('content state mounts the WebView with the title', (t) async {
    final host = _FakeHost();
    await t.pumpWidget(_app(_card(host)));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('fake-webview')), findsOneWidget);
    expect(find.text('Chart'), findsOneWidget);
    expect(host.reads, 1);
  });

  testWidgets('error state shows the detail and retry reloads', (t) async {
    final host = _FakeHost()..error = 'boom';
    await t.pumpWidget(_app(_card(host)));
    await t.pumpAndSettle();
    expect(find.text('Unable to load interactive view'), findsOneWidget);
    expect(find.text('boom'), findsOneWidget);
    host.error = null;
    await t.tap(find.text('Retry'));
    await t.pumpAndSettle();
    expect(find.byKey(const Key('fake-webview')), findsOneWidget);
    expect(host.reads, 2);
  });

  testWidgets('offline shows the library-missing state', (t) async {
    final host = _FakeHost(online: false);
    await t.pumpWidget(_app(_card(host)));
    await t.pumpAndSettle();
    expect(find.text('Workspace is offline. Reconnect and retry'), findsOneWidget);
    expect(find.byKey(const Key('fake-webview')), findsNothing);
  });

  testWidgets('row projection: pending and invalid notices, real card', (t) async {
    final host = _FakeHost();
    Widget pane(String markdown, {bool streaming = false}) => MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiLight(),
          localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
          home: Scaffold(
            body: RowRenderContext(
              genUiHost: host,
              genUiWorkspacePath: '/w',
              genUiSessionId: 's1',
              child: RowView(AssistantTextRow('r1',
                  markdown: markdown,
                  streaming: streaming,
                  timeLabel: '12:00')),
            ),
          ),
        );
    Future<void> pumpN() async {
      for (var i = 0; i < 5; i++) {
        await t.pump(const Duration(milliseconds: 50));
      }
    }

    // Pending: unclosed directive while streaming (the caret animates, so no
    // pumpAndSettle).
    await t.pumpWidget(pane('intro\n\n::visualize{', streaming: true));
    await pumpN();
    expect(find.byKey(const Key('gen-ui-pending')), findsOneWidget);
    // Invalid: bad path after completion.
    await t.pumpWidget(pane('::visualize{"path":""}'));
    await pumpN();
    expect(find.byKey(const Key('gen-ui-invalid')), findsOneWidget);
    // Valid: card mounts.
    await t.pumpWidget(
        pane('text before\n\n::visualize{"path":"/w/chart.html","title":"Chart"}'));
    await pumpN();
    // RowRenderContext does not carry a factory: the card mounts with the
    // default platform factory, which reports an error frame on the test VM.
    expect(find.byType(GenUiCard), findsOneWidget);
  });

  testWidgets('a host builder gets the same projection', (t) async {
    // The app draws assistant text with its own builder (session_screen.dart's
    // assistantTextBuilder), so the pane's row is not the only surface that has
    // to project a reply. genUiAssistantParts is what a host builder calls, and
    // this drives it the way that builder does: text through the host's own
    // renderer, everything else from the projection.
    final host = _FakeHost();
    Widget hostRow(String markdown, {bool streaming = false}) => MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: ReevTheme.zaiLight(),
          localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
          home: Scaffold(
            body: RowRenderContext(
              genUiHost: host,
              genUiWorkspacePath: '/w',
              genUiSessionId: 's1',
              child: Builder(builder: (ctx) {
                final parts = genUiAssistantParts(
                  ctx,
                  markdown: markdown,
                  streaming: streaming,
                  renderText: (text, s) => Text(text),
                );
                return Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: parts);
              }),
            ),
          ),
        );
    Future<void> pumpN() async {
      for (var i = 0; i < 5; i++) {
        await t.pump(const Duration(milliseconds: 50));
      }
    }

    await t.pumpWidget(hostRow(
        'text before\n\n::visualize{"path":"/w/chart.html","title":"Chart"}'));
    await pumpN();
    expect(find.byType(GenUiCard), findsOneWidget,
        reason: 'a valid reference becomes the card, not text');
    expect(find.textContaining('::visualize'), findsNothing);

    await t.pumpWidget(hostRow('::visualize{"path":""}'));
    await pumpN();
    expect(find.byKey(const Key('gen-ui-invalid')), findsOneWidget,
        reason: 'a recognised directive with no usable path gets its status');
    // The notice's own sentence names the directive syntax, so the absence to
    // assert is the raw marker itself, not the word.
    expect(find.text('::visualize{"path":""}'), findsNothing,
        reason: 'the marker is replaced by the notice, not left beside it');

    await t.pumpWidget(hostRow('intro\n\n::visualize{', streaming: true));
    await pumpN();
    expect(find.byKey(const Key('gen-ui-pending')), findsOneWidget,
        reason: 'a half-arrived directive is pending while the text grows');
    expect(find.textContaining('::visualize'), findsNothing);
  });

  testWidgets('an expanded card comes back expanded after its row remounts',
      (t) async {
    // An expanded card is 560 tall plus its header: give the surface room.
    t.view.physicalSize = const Size(800, 1400);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.resetPhysicalSize);
    addTearDown(t.view.resetDevicePixelRatio);
    final memo = GroupOpenStore();
    Widget tree(Widget child) => _app(GroupOpenMemo(memo: memo, child: child));
    await t.pumpWidget(tree(_card(_FakeHost())));
    await t.pumpAndSettle();
    await t.tap(find.descendant(
        of: find.byType(ReevGenUiWebCard), matching: find.byType(IconButton)));
    await t.pumpAndSettle();
    expect(t.widget<ReevGenUiWebCard>(find.byType(ReevGenUiWebCard)).expanded,
        isTrue);

    await t.pumpWidget(tree(const SizedBox())); // row disposed
    await t.pumpWidget(tree(_card(_FakeHost()))); // row built again
    await t.pumpAndSettle();
    expect(t.widget<ReevGenUiWebCard>(find.byType(ReevGenUiWebCard)).expanded,
        isTrue,
        reason: 'still expanded');
  });
}
