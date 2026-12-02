import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/gen_ui_contract.dart';
import 'package:reev_session_pane/src/logic/gen_ui_wrapper.dart';

void main() {
  test('CSP pins the 7 static CDNs and blocks connect/frame/object', () {
    final csp = genUiContentSecurityPolicy();
    for (final domain in genUiStaticDomains) {
      expect(csp, contains('https://$domain'));
    }
    expect(csp, contains("default-src 'none'"));
    expect(csp, contains("connect-src 'none'"));
    expect(csp, contains("frame-src 'none'"));
    expect(csp, contains("object-src 'none'"));
    expect(csp, contains("base-uri 'none'"));
    expect(csp, contains("form-action 'none'"));
  });

  test('wrapper embeds CSP meta, shim, theme, direction and the fragment', () {
    final html = buildGenUiWrapperHtml(
      fragment: '<div id="app">hi</div>',
      theme: 'dark',
      direction: TextDirectionLike.rtl,
      styleVariables: const {'--gen-ui-card': '#112233'},
      title: 'Chart "A" <B>',
    );
    expect(html, contains('http-equiv="Content-Security-Policy"'));
    expect(html, contains('window.__genUiShim'));
    expect(html, contains('document.documentElement.dataset.theme="dark"'));
    expect(html, contains('<html dir="rtl">'));
    expect(html, contains('--gen-ui-card: #112233;'));
    expect(html, contains('<div id="app">hi</div>'));
    expect(html, contains('<title>Chart &quot;A&quot; &lt;B&gt;</title>'));
    expect(html, isNot(contains('Chart "A" <B>')));
  });

  test('deliver statement JSON-escapes the envelope', () {
    final stmt = genUiDeliverStatement('{"jsonrpc":"2.0","id":1}');
    expect(stmt, startsWith('window.__genUiShim'));
    expect(stmt, contains('\\"jsonrpc\\"'));
  });
}
