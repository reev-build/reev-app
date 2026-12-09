// Goldens: the GenUiCard itself - content state - en + ar, phone viewports only
// (390x844, 412x915, 430x932). Fake WebView: no platform WebView on the test VM;
// platform sandbox behavior is device-verified.
//
// The scene used to carry two RowView(AssistantTextRow) rows under the card
// (one invalid reference, one unclosed directive while streaming), which made
// this the golden of the pane's own row as well as of the card. Those rows are
// the wire-row arm and they are gone; the card is the same widget whether it
// sits inside a RowView or on its own, and the row chrome was all the arm rows
// added. The pending and invalid notices they drew are pinned by key in
// gen_ui_card_test.dart and, on the path that ships, in
// app/test/gen_ui_reply_card_test.dart. This is a scene change, not a behaviour
// change: the card's own pixels in each of the six masters are unchanged.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

class _Host implements GenUiHost {
  @override
  final bool online = true;
  @override
  Future<({String path, String html})> readDocument(
          GenUiStateTarget t) async =>
      (path: t.path, html: '<div>x</div>');
  @override
  Future<Object?> getState(GenUiStateTarget t) async => null;
  @override
  Future<void> setState(GenUiStateTarget t, GenUiWidgetState s) async {}
  @override
  Stream<GenUiWidgetState?> onStateChanged(GenUiStateTarget t) =>
      const Stream.empty();
  @override
  bool get canSendFollowUp => true;
  @override
  Future<void> sendFollowUp(GenUiStateTarget t, String p, String? ti) async {}
  @override
  Future<void> openExternal(String u) async {}
}

class _FakeWebView extends GenUiWebViewHandle {
  @override
  Widget build(BuildContext context) => Container(
        decoration: BoxDecoration(
          color: const Color(0xFF20242B),
          borderRadius: BorderRadius.circular(8),
        ),
        alignment: Alignment.center,
        child: const Text('WebView',
            style: TextStyle(color: Color(0xFF9AA4B2), fontSize: 12)),
      );
  @override
  void runJavaScript(String statement) {}
  @override
  void dispose() {}
}

Widget _scene({required bool rtl}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: RowRenderContext(
          genUiHost: _Host(),
          genUiWorkspacePath: '/w',
          genUiSessionId: 's1',
          child: ListView(
            padding: const EdgeInsets.all(12),
            children: [
              GenUiCard(
                reference: const GenUiReference(
                    path: '/w/chart.html', title: 'Weekly chart'),
                target: const GenUiStateTarget(
                    workspacePath: '/w',
                    sessionId: 's1',
                    path: '/w/chart.html'),
                host: _Host(),
                webViewFactory: (
                        {required html,
                        required onGuestMessage,
                        required onCrash,
                        required onTouch,
                        required onNavigationBlocked}) =>
                    _FakeWebView(),
              ),
            ],
          ),
        ),
      ),
    );

void main() {
  const sizes = {
    '390x844': Size(390, 844),
    '412x915': Size(412, 915),
    '430x932': Size(430, 932),
  };
  for (final rtl in [false, true]) {
    for (final e in sizes.entries) {
      testWidgets('gen_ui ${rtl ? "ar" : "en"} ${e.key}', (t) async {
        t.view.physicalSize = e.value;
        t.view.devicePixelRatio = 1.0;
        addTearDown(t.view.reset);
        await t.pumpWidget(_scene(rtl: rtl));
        for (var i = 0; i < 6; i++) {
          await t.pump(const Duration(milliseconds: 50));
        }
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile(
              'goldens/gen_ui_${rtl ? "ar" : "en"}_${e.key}.png'),
        );
      });
    }
  }
}
