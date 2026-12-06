import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/browser_pane.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

const _channel = MethodChannel('reev/browser');

Widget _wrap(Widget child, {String lang = 'en'}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

/// Stands in for the host: remembers where it was sent, and answers `state`
/// with the URL it now holds. [error] makes `navigate` refuse.
class _FakeHost {
  _FakeHost({this.supported = true, this.error, this.message});

  final bool supported;
  String? url;
  final String? error;
  final String? message;
  final List<String> navigations = [];

  Future<Object?> handle(MethodCall call) async {
    if (!supported) return <String, Object?>{'supported': false};
    switch (call.method) {
      case 'surface':
        return <String, Object?>{
          'supported': true,
          'workspaceKey': 'ws-1',
          'url': url ?? '',
          'title': '',
        };
      case 'state':
        return <String, Object?>{'supported': true, 'url': url ?? '', 'title': ''};
      case 'navigate':
        final args = (call.arguments as Map).cast<String, Object?>();
        final target = args['url'] as String;
        if (error != null) {
          return <String, Object?>{
            'supported': true,
            'error': error,
            'message': message,
          };
        }
        navigations.add(target);
        url = target;
        return <String, Object?>{'supported': true, 'url': target};
      case 'reload':
        return <String, Object?>{'supported': true};
    }
    return null;
  }
}

Widget _surface(String key) =>
    Text('surface:$key', textDirection: TextDirection.ltr);

/// The pane asks the host which surface to show, so what it renders depends on
/// a channel round trip: one pump runs it, the next renders what it answered.
Future<void> _settle(WidgetTester t) async {
  await t.pump();
  await t.pump(const Duration(milliseconds: 100));
}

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

  testWidgets('empty state until the browser has a page', (t) async {
    final host = _FakeHost();
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    await t.pumpWidget(_wrap(const BrowserPane()));
    await _settle(t);
    expect(find.byKey(const Key('webViewPaneEmpty')), findsOneWidget);
    expect(find.textContaining('No interactive preview yet'), findsOneWidget);
    expect(find.byKey(const Key('webViewAddress')), findsNothing);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('no host: the bar keeps the requested URL, nothing is behind it',
      (t) async {
    final host = _FakeHost(supported: false);
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    await t.pumpWidget(_wrap(BrowserPane(
      initialUrl: 'https://example.com',
      surfaceBuilder: _surface,
    )));
    await _settle(t);
    // Where the tab was pointed is still shown (open-external works with no
    // engine), but no page is behind it and the host was never sent anywhere.
    expect(find.byKey(const Key('webViewAddress')), findsOneWidget);
    expect(find.textContaining('No interactive preview yet'), findsOneWidget);
    expect(find.byType(AndroidView), findsNothing);
    expect(find.textContaining('surface:'), findsNothing);
    expect(host.navigations, isEmpty);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('the bar drives the host, and a bare domain is normalized',
      (t) async {
    final host = _FakeHost();
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    await t.pumpWidget(_wrap(BrowserPane(
      initialUrl: 'example.com',
      surfaceBuilder: _surface,
    )));
    await _settle(t);
    expect(find.byKey(const Key('webViewAddress')), findsOneWidget);
    expect(host.navigations, ['https://example.com']);
    expect(find.text('surface:ws-1'), findsOneWidget);

    // Typing navigates the host, not a controller of our own.
    await t.enterText(find.byKey(const Key('webViewAddress')), 'reev.dev/docs');
    await t.testTextInput.receiveAction(TextInputAction.go);
    await _settle(t);
    expect(host.navigations, ['https://example.com', 'https://reev.dev/docs']);

    // Reload asks the host to reload the same surface, so the view is kept.
    await t.tap(find.byKey(const Key('webViewReload')));
    await _settle(t);
    expect(find.text('surface:ws-1'), findsOneWidget);

    // Garbage input is rejected (original: navigate returns void).
    await t.enterText(find.byKey(const Key('webViewAddress')), 'not a url');
    await t.testTextInput.receiveAction(TextInputAction.go);
    await _settle(t);
    expect(host.navigations.length, 2);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('a tab that changes its URL follows it, instead of keeping the old page',
      (t) async {
    final host = _FakeHost();
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    Widget build(String url) => _wrap(BrowserPane(
          initialUrl: url,
          surfaceBuilder: _surface,
        ));
    await t.pumpWidget(build('https://example.com'));
    await _settle(t);
    expect(host.navigations, ['https://example.com']);

    await t.pumpWidget(build('https://reev.dev/docs'));
    await _settle(t);
    expect(host.navigations, ['https://example.com', 'https://reev.dev/docs']);
    expect(t.takeException(), isNull);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('the bar follows the host when the agent moves the page',
      (t) async {
    final host = _FakeHost();
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    await t.pumpWidget(_wrap(BrowserPane(
      initialUrl: 'https://example.com',
      surfaceBuilder: _surface,
    )));
    await _settle(t);
    expect(find.text('https://example.com'), findsOneWidget);

    // The agent navigates the same WebView while the pane is open. The poll is
    // 800ms, so one interval plus a frame is enough to see the bar catch up.
    host.url = 'https://reev.dev/docs';
    await t.pump(const Duration(milliseconds: 900));
    await t.pump();
    expect(find.text('https://reev.dev/docs'), findsOneWidget);
    expect(find.text('https://example.com'), findsNothing);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('a refused URL says why instead of failing silently', (t) async {
    final host = _FakeHost(
      error: 'navigation_blocked',
      message: 'private or loopback host refused: 127.0.0.1',
    );
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    await t.pumpWidget(_wrap(BrowserPane(
      initialUrl: 'http://127.0.0.1:9999/x',
      surfaceBuilder: _surface,
    )));
    await _settle(t);
    expect(find.byKey(const Key('webViewError')), findsOneWidget);
    expect(find.textContaining('loopback host refused'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('Arabic labels from reev_l10n', (t) async {
    final host = _FakeHost();
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(_channel, host.handle);
    await t.pumpWidget(_wrap(
        BrowserPane(
          initialUrl: 'https://reev.dev',
          surfaceBuilder: _surface,
        ),
        lang: 'ar'));
    await _settle(t);
    expect(find.byTooltip('إعادة تحميل المعاينة'), findsOneWidget);
    expect(find.byTooltip('فتح في متصفح النظام'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });
}
