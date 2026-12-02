import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/plugins/mcp_apps.dart';
import 'package:reev_app/shell/plugins/plugins_hub.dart';
import 'package:reev_app/shell/plugins/plugin_pane_host.dart';
import 'package:reev_design/reev_design.dart';

Widget _paneApp(
        {required ProviderContainer container, required PluginPaneHost host}) =>
    UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        localizationsDelegates: AppL10n.delegates,
        supportedLocales: AppL10n.supportedLocales,
        home: Scaffold(body: host),
      ),
    );

void main() {
  final descriptor = normalizeMcpToolUiMeta({
    'ui': {
      'resourceUri': 'ui://acme/chart',
      'csp': {'connectDomains': ['https://api.acme.test']},
    },
  });

  testWidgets('loads resource and mounts the sandboxed webview with merged CSP',
      (t) async {
    PluginWebViewSpec? captured;
    final container = ProviderContainer(overrides: [
      pluginResourceLoaderProvider.overrideWithValue((scope, uri) async {
        expect(uri, 'ui://acme/chart');
        return PluginResource(
          html: '<html><head><title>c</title></head><body>hi</body></html>',
          meta: {
            'ui': {'csp': {'resourceDomains': ['https://cdn.acme.test']}},
            'zcode/csp': {'unsafeEval': true},
          },
        );
      }),
    ]);
    container
        .read(pluginPaneProvider('tool:t1').notifier)
        .load(descriptor: descriptor, title: 'Acme Chart');
    await t.pumpWidget(_paneApp(
      container: container,
      host: PluginPaneHost(
        scopeId: 'tool:t1',
        title: 'Acme Chart',
        webViewBuilder: (spec) {
          captured = spec;
          return const SizedBox(key: Key('fake-wv'));
        },
      ),
    ));
    await t.pump();
    await t.pump();
    final s = container.read(pluginPaneProvider('tool:t1'));
    expect(s.state, ReevPluginPaneState.ready);
    expect(find.byKey(const Key('fake-wv')), findsOneWidget);
    expect(captured, isNotNull);
    expect(captured!.csp, contains('connect-src https://api.acme.test'));
    expect(captured!.csp, contains('https://cdn.acme.test'));
    expect(captured!.csp, contains("'unsafe-eval'"));
    expect(captured!.html, contains('Content-Security-Policy'));
    expect(captured!.html.indexOf('Content-Security-Policy'),
        lessThan(captured!.html.indexOf('<title>')));
    expect(captured!.portName, 'plugin-sandbox-rpc');
    expect(captured!.baseUrl, 'https://plugin-sandbox.invalid/');
    container.dispose();
  });

  testWidgets('needs install gate shows summary, install runs then reloads',
      (t) async {
    var loads = 0;
    var installs = 0;
    final container = ProviderContainer(overrides: [
      pluginResourceLoaderProvider.overrideWithValue((scope, uri) async {
        loads++;
        if (loads == 1) {
          throw const PluginNeedsInstall(installSummary: '3 packages, 2.6 MB');
        }
        return const PluginResource(html: '<p>ok</p>');
      }),
      pluginInstallRunnerProvider.overrideWithValue((scope) async* {
        installs++;
        yield 0.5;
        yield null;
      }),
    ]);
    container
        .read(pluginPaneProvider('tool:t2').notifier)
        .load(descriptor: descriptor, title: 'Acme');
    await t.pumpWidget(_paneApp(
      container: container,
      host: PluginPaneHost(
        scopeId: 'tool:t2',
        title: 'Acme',
        webViewBuilder: (s) => const SizedBox(key: Key('fake-wv')),
      ),
    ));
    await t.pump();
    await t.pump();
    expect(find.text('3 packages, 2.6 MB'), findsOneWidget);
    await t.tap(find.text('Install'));
    await t.pump();
    await t.pump();
    await t.pump();
    expect(installs, 1);
    expect(loads, 2, reason: 'reload after install');
    expect(container.read(pluginPaneProvider('tool:t2')).state,
        ReevPluginPaneState.ready);
    container.dispose();
  });

  testWidgets(
      'auth-required load begins auth, shows the auth webview, intercepts the '
      'redirect, completes auth and retries', (t) async {
    var loads = 0;
    var begins = 0;
    final completions = <Map<String, String>>[];
    PluginWebViewSpec? captured;
    final container = ProviderContainer(overrides: [
      pluginResourceLoaderProvider.overrideWithValue((scope, uri) async {
        loads++;
        if (loads == 1) throw const PluginAuthRequired();
        return const PluginResource(html: '<p>ok</p>');
      }),
      pluginBeginAuthProvider.overrideWithValue((scope) async {
        begins++;
        return 'https://auth.acme.test/start';
      }),
      pluginCompleteAuthProvider.overrideWithValue((scope, params) async {
        completions.add(params);
        return true;
      }),
    ]);
    container
        .read(pluginPaneProvider('tool:t3').notifier)
        .load(descriptor: descriptor, title: 'Acme', serverName: 'acme');
    await t.pumpWidget(_paneApp(
      container: container,
      host: PluginPaneHost(
          scopeId: 'tool:t3',
          title: 'Acme',
          webViewBuilder: (s) {
            captured = s;
            return const SizedBox(key: Key('fake-wv'));
          }),
    ));
    await t.pump();
    await t.pump();
    // Auth spec mounted: the provider page loads inside the pane webview.
    expect(begins, 1);
    expect(captured, isNotNull);
    expect(captured!.isAuth, isTrue);
    expect(captured!.authUrl, 'https://auth.acme.test/start');
    // The webview intercepted the loopback redirect.
    captured!.onAuthRedirect!(parseAuthRedirectParams(
        '$kMcpAppsRedirectUri?state=s1&code=c1&utm_source=x'));
    for (var i = 0; i < 5; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
    expect(completions, hasLength(1));
    expect(completions.single,
        {'state': 's1', 'code': 'c1', 'utm_source': 'x'});
    expect(loads, 2, reason: 'retried after authorization');
    expect(container.read(pluginPaneProvider('tool:t3')).state,
        ReevPluginPaneState.ready);
    container.dispose();
  });

  test('bridge sink forwards serverName+toolCallId+message to the hub',
      () async {
    final calls = <List<Object?>>[];
    final container = ProviderContainer(overrides: [
      hostRpcProvider.overrideWithValue((method, params) async {
        calls.add([method, params]);
        return {};
      }),
    ]);
    container.read(pluginScopeServerProvider.notifier).state = {
      'tool:t9': 'acme',
    };
    container.read(pluginScopeToolCallProvider.notifier).state = {
      'tool:t9': 't9',
    };
    container.read(realPluginBridgeSinkProvider)('tool:t9', '{"jsonrpc":"2.0"}');
    await Future<void>.delayed(Duration.zero);
    expect(calls, hasLength(1));
    expect(calls.single[0], 'host/mcp-apps/uiMessage');
    final params = calls.single[1] as Map<String, dynamic>;
    expect(params['serverName'], 'acme');
    expect(params['toolCallId'], 't9');
    expect(params['message'], '{"jsonrpc":"2.0"}');
    container.dispose();
  });

  test('injectCspMeta handles missing head', () {
    expect(injectCspMeta('<p>x</p>', "default-src 'none'"),
        startsWith('<meta http-equiv="Content-Security-Policy"'));
  });

  test('parseAuthRedirectParams keeps only the completeAuth keys', () {
    final p = parseAuthRedirectParams(
        '$kMcpAppsRedirectUri?state=s&code=c&error=&channel_id=ch'
        '&utm_source=u&utm_campaign=cmp&bogus=1');
    expect(p['state'], 's');
    expect(p['code'], 'c');
    expect(p['error'], '');
    expect(p['channel_id'], 'ch');
    expect(p['utm_source'], 'u');
    expect(p['utm_campaign'], 'cmp');
    expect(p.containsKey('bogus'), isFalse);
    expect(parseAuthRedirectParams(kMcpAppsRedirectUri), isEmpty);
  });

  test('buildUiMessageDispatchJs dispatches the contractual DOM event', () {
    final js = buildUiMessageDispatchJs('{"jsonrpc":"2.0","id":1}');
    expect(js, contains('CustomEvent("$kMcpAppsUiDomEvent"'));
    // The payload interpolates as a JSON-encoded JS string literal.
    expect(js, contains(jsonEncode('{"jsonrpc":"2.0","id":1}')));
  });

  test('buildGuestPostMessageShimJs forwards window.postMessage to the port',
      () {
    final js = buildGuestPostMessageShimJs(kPluginSandboxPortName);
    // Bracket access: the port name contains hyphens.
    expect(js, contains('window[${jsonEncode(kPluginSandboxPortName)}]'));
    expect(js, contains('window.postMessage=function'));
  });
}
