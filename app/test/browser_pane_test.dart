import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/browser_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

final _hub = (base: Uri.parse('http://127.0.0.1:8787'), token: 'tok');

Widget _wrap(Widget child, {String lang = 'en'}) => ProviderScope(
      overrides: [hubHttpProvider.overrideWithValue(_hub)],
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: Locale(lang),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        home: Scaffold(body: child),
      ),
    );

void main() {
  setUpAll(loadReevTestFonts);

  test('normalizeAddressInput matches the original rules', () {
    expect(normalizeAddressInput('  https://a.b/c '), 'https://a.b/c');
    expect(normalizeAddressInput('http://x.io'), 'http://x.io');
    expect(normalizeAddressInput('example.com'), 'https://example.com');
    expect(normalizeAddressInput('example.com/path?q=1'),
        'https://example.com/path?q=1');
    expect(normalizeAddressInput('not a url'), isNull);
    expect(normalizeAddressInput(''), isNull);
    expect(normalizeAddressInput('localhost:3000'), isNull);
  });

  group('resolveFrameUrl (merged-19 contract)', () {
    test('hub-relative path resolves on the hub with a Bearer header', () {
      final r = resolveFrameUrl('/api/v1/workspace-html?path=/x.html', _hub)!;
      expect(r.uri.toString(),
          'http://127.0.0.1:8787/api/v1/workspace-html?path=/x.html');
      expect(r.headers, {'Authorization': 'Bearer tok'});
    });

    test('hub-relative path without a hub cannot load', () {
      expect(resolveFrameUrl('/api/v1/workspace-html?path=/x', null), isNull);
    });

    test('external site goes through the webview proxy, token in header only',
        () {
      final r = resolveFrameUrl('https://example.com/a?b=c', _hub)!;
      expect(r.uri.toString(),
          'http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Fexample.com%2Fa%3Fb%3Dc');
      expect(r.headers, {'Authorization': 'Bearer tok'});
      expect(r.uri.query, isNot(contains('tok')));
    });

    test('external site without a hub loads directly', () {
      final r = resolveFrameUrl('https://example.com', null)!;
      expect(r.uri.toString(), 'https://example.com');
      expect(r.headers, isNull);
    });

    test('loopback URL on the hub port loads directly with auth', () {
      final r = resolveFrameUrl('http://127.0.0.1:8787/api/v1/x', _hub)!;
      expect(r.uri.toString(), 'http://127.0.0.1:8787/api/v1/x');
      expect(r.headers, {'Authorization': 'Bearer tok'});
    });

    test('loopback URL on another port loads directly without auth', () {
      final r = resolveFrameUrl('http://localhost:3000/', _hub)!;
      expect(r.uri.toString(), 'http://localhost:3000/');
      expect(r.headers, isNull);
    });

    test('non-http schemes are rejected', () {
      expect(resolveFrameUrl('ftp://x', _hub), isNull);
    });
  });

  testWidgets('empty state until a URL exists', (t) async {
    await t.pumpWidget(_wrap(const BrowserPane()));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(const Key('webViewPaneEmpty')), findsOneWidget);
    expect(find.textContaining('No interactive preview yet'), findsOneWidget);
    expect(find.byKey(const Key('webViewAddress')), findsNothing);
  });

  testWidgets('bar renders, navigate and reload drive the web view',
      (t) async {
    await t.pumpWidget(_wrap(BrowserPane(
      initialUrl: '/api/v1/workspace-html?path=/demo.html',
      webViewBuilder: (target, reloadKey) {
        final auth = target.headers?['Authorization'] ?? '-';
        return Text('wv:${target.uri}#$reloadKey#$auth',
            textDirection: TextDirection.ltr);
      },
    )));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(const Key('webViewAddress')), findsOneWidget);
    expect(
        find.text(
            'wv:http://127.0.0.1:8787/api/v1/workspace-html?path=/demo.html#0#Bearer tok'),
        findsOneWidget);

    // Navigate to a bare domain: normalized, then proxied through the hub.
    await t.enterText(find.byKey(const Key('webViewAddress')), 'example.com');
    await t.testTextInput.receiveAction(TextInputAction.go);
    await t.pump();
    expect(
        find.text(
            'wv:http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Fexample.com#1#Bearer tok'),
        findsOneWidget);

    // Reload bumps the reload key, keeping the target.
    await t.tap(find.byKey(const Key('webViewReload')));
    await t.pump();
    expect(
        find.text(
            'wv:http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Fexample.com#2#Bearer tok'),
        findsOneWidget);

    // Garbage input is rejected (original: navigate returns void).
    await t.enterText(find.byKey(const Key('webViewAddress')), 'not a url');
    await t.testTextInput.receiveAction(TextInputAction.go);
    await t.pump();
    expect(
        find.text(
            'wv:http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Fexample.com#2#Bearer tok'),
        findsOneWidget);
  });

  testWidgets('a tab that changes its URL follows it, instead of keeping the old page',
      (t) async {
    // The side pane keeps one BrowserPane while a tab's path changes (a tool
    // opening another page in the same tab). initState alone left the pane on
    // the first URL - a stale address bar over a stale page.
    Widget build(String url) => _wrap(BrowserPane(
          initialUrl: url,
          webViewBuilder: (target, reloadKey) => Text('wv:${target.uri}',
              textDirection: TextDirection.ltr),
        ));
    await t.pumpWidget(build('https://example.com'));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('wv:http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Fexample.com'),
        findsOneWidget);

    await t.pumpWidget(build('https://reev.dev/docs'));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('wv:http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Freev.dev%2Fdocs'),
        findsOneWidget);
    expect(find.text('wv:http://127.0.0.1:8787/api/v1/webview-proxy?u=https%3A%2F%2Fexample.com'),
        findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('Arabic labels from reev_l10n', (t) async {
    await t.pumpWidget(_wrap(
        BrowserPane(
            initialUrl: 'https://reev.dev',
            webViewBuilder: (u, k) => const SizedBox()),
        lang: 'ar'));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byTooltip('إعادة تحميل المعاينة'), findsOneWidget);
    expect(find.byTooltip('فتح في متصفح النظام'), findsOneWidget);
  });

  group('the web view follows http(s) and nothing else', () {
    test('http and https are allowed, every other scheme is cancelled', () {
      expect(allowWebViewNavigation(Uri.parse('http://example.com/a')), isTrue);
      expect(allowWebViewNavigation(Uri.parse('https://example.com/a')), isTrue);
      for (final url in [
        'javascript:alert(1)',
        'intent://scan/#Intent;scheme=zxing;end',
        'file:///data/data/dev.reev/files/x.html',
        'content://media/external/images/1',
        'mailto:a@b.c',
        'tel:+201145141968',
      ]) {
        expect(allowWebViewNavigation(Uri.parse(url)), isFalse, reason: url);
      }
    });
  });

  group('the bearer token goes only to the hub\'s exact origin', () {
    test('a same-origin request carries the header', () {
      final r = resolveFrameUrl('/api/v1/workspace-html?path=/x.html', _hub)!;
      expect(r.headers, {'Authorization': 'Bearer tok'});
    });

    test('the same host and port on another scheme gets nothing', () {
      // The hub is http://127.0.0.1:8787. This is the case the host+port
      // comparison used to bless.
      final r = resolveFrameUrl('https://127.0.0.1:8787/x', _hub)!;
      expect(r.headers, isNull);
    });

    test('another loopback port gets nothing', () {
      final r = resolveFrameUrl('http://127.0.0.1:9999/x', _hub)!;
      expect(r.headers, isNull);
    });

    test('an external site goes through the hub proxy, token in the header', () {
      // External browsing is proxied by the hub, so the request really is to
      // the hub's origin and does carry the token - in the header, never in
      // the URL.
      final r = resolveFrameUrl('https://example.com/x', _hub)!;
      expect(isHubOrigin(r.uri, _hub.base), isTrue);
      expect(r.uri.toString(), contains('/api/v1/webview-proxy'));
      expect(r.headers, {'Authorization': 'Bearer tok'});
      expect(r.uri.toString(), isNot(contains('tok')));
    });
  });
}
