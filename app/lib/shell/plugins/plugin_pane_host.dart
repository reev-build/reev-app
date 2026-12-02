/// App-side host for the plugin / MCP-app side pane: owns the load lifecycle
/// (descriptor -> ui:// resource -> sandboxed webview) and feeds
/// ReevPluginPane. The webview is injectable so widget tests run without a
/// platform; the resource/install IO sits behind injectable functions so the
/// hub RPC wiring lands in one place.
library;

import 'dart:async';
import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:webview_flutter/webview_flutter.dart';

import '../../l10n/app_localization.dart';
import 'mcp_apps.dart';

/// Opaque origin the sandboxed HTML runs on. The ui:// scheme can't be a
/// baseUrl on Android; CSP meta + the navigation delegate do the sandboxing.
const kPluginSandboxBaseUrl = 'https://plugin-sandbox.invalid/';

/// Inserts the CSP <meta> right after <head...> (or prepends when the HTML
/// has no head). CSP uses only single quotes, so the attribute is safe.
String injectCspMeta(String html, String csp) {
  final meta = '<meta http-equiv="Content-Security-Policy" content="$csp">';
  final m = RegExp('<head[^>]*>', caseSensitive: false).firstMatch(html);
  if (m == null) return '$meta$html';
  return html.replaceRange(m.end, m.end, meta);
}

/// Everything the (real or fake) webview needs.
class PluginWebViewSpec {
  PluginWebViewSpec({
    required this.html,
    required this.csp,
    required this.allow,
    required this.portName,
    required this.baseUrl,
    required this.onBridgeMessage,
    this.reloadKey = 0,
  })  : authUrl = null,
        onAuthRedirect = null;

  /// OAuth mode (ext delta-38a): the webview loads the provider's
  /// authorization page itself; the host intercepts the loopback redirect
  /// and hands the query params to [onAuthRedirect] for
  /// host/mcp-apps/completeAuth.
  PluginWebViewSpec.auth({
    required String url,
    required void Function(Map<String, String> params) onAuthRedirect,
    this.reloadKey = 0,
  })  : authUrl = url,
        onAuthRedirect = onAuthRedirect,
        html = '',
        csp = '',
        allow = '',
        portName = kPluginSandboxPortName,
        baseUrl = '',
        onBridgeMessage = _noopBridgeMessage;

  final String html;
  final String csp;

  /// iframe `allow` equivalent, informational on mobile (permissions are
  /// declared but only honored where the platform supports them).
  final String allow;
  final String portName;
  final String baseUrl;
  final void Function(String message) onBridgeMessage;
  final int reloadKey;

  /// Set in auth mode: the provider authorization URL to load.
  final String? authUrl;

  /// Set in auth mode: called with the params parsed off the intercepted
  /// loopback redirect.
  final void Function(Map<String, String> params)? onAuthRedirect;

  bool get isAuth => authUrl != null;

  /// Set by the webview builder: delivers a host->guest message into the
  /// page (ui/* notifications). Null until the native webview mounts.
  void Function(String message)? deliverToGuest;
}

void _noopBridgeMessage(String _) {}

/// Pulls the OAuth completion params off an intercepted loopback redirect
/// (host/mcp-apps/completeAuth payload minus serverName; ext delta-38a).
Map<String, String> parseAuthRedirectParams(String url) {
  final q = Uri.parse(url).queryParameters;
  const keys = [
    'state',
    'code',
    'error',
    'channel_id',
    'utm_source',
    'utm_campaign',
  ];
  return {for (final k in keys) if (q[k] != null) k: q[k]!};
}

/// Host->guest delivery (ext delta-38b): re-dispatch the message as a
/// CustomEvent(kMcpAppsUiDomEvent); detail is the parsed message when it is
/// JSON, else the raw string. The message is JSON-encoded into a JS string
/// literal, so arbitrary payloads interpolate safely.
String buildUiMessageDispatchJs(String message) {
  final lit = jsonEncode(message);
  return '(()=>{var d;try{d=JSON.parse($lit);}catch(e){d=$lit;}'
      'window.dispatchEvent(new CustomEvent("$kMcpAppsUiDomEvent",{detail:d}));})();';
}

/// Guest->host bridge (ext delta-38b): stock @mcp-ui guest SDKs talk over
/// window.postMessage; forward every call onto the sandbox RPC port (and
/// keep the original behavior for in-page listeners).
String buildGuestPostMessageShimJs(String portName) {
  final port = jsonEncode(portName);
  return '(()=>{if(window.__reevShim)return;window.__reevShim=1;'
      'var o=window.postMessage.bind(window);'
      'window.postMessage=function(m,t){'
      'try{window[$port].postMessage(typeof m==="string"?m:JSON.stringify(m));}catch(e){}'
      'return o(m,t);};})();';
}

typedef PluginWebViewBuilder = Widget Function(PluginWebViewSpec spec);

/// ui:// resource payload from the hub (MCP read-resource).
class PluginResource {
  const PluginResource({required this.html, this.meta = const {}});
  final String html;
  final Map<String, dynamic> meta;
}

/// Thrown by the resource loader when the app is not installed yet; carries
/// the caller-formatted summary for the install gate ("3 packages, 2.6 MB").
class PluginNeedsInstall implements Exception {
  const PluginNeedsInstall({this.installSummary});
  final String? installSummary;
}

/// Thrown by the loader/bridge when the server says authorization is
/// required; the controller runs beginAuth -> browser -> poll -> retry.
class PluginAuthRequired implements Exception {
  const PluginAuthRequired();
}

class PluginPaneState {
  const PluginPaneState({
    this.state = ReevPluginPaneState.loading,
    this.title = '',
    this.expanded = false,
    this.installSummary,
    this.installing = false,
    this.installProgress,
    this.errorBody,
    this.spec,
    this.reloadKey = 0,
  });
  final ReevPluginPaneState state;
  final String title;
  final bool expanded;
  final String? installSummary;
  final bool installing;
  final double? installProgress;
  final String? errorBody;
  final PluginWebViewSpec? spec;
  final int reloadKey;

  PluginPaneState copy({
    ReevPluginPaneState? state,
    String? title,
    bool? expanded,
    String? installSummary,
    bool? installing,
    double? installProgress,
    String? errorBody,
    PluginWebViewSpec? spec,
    int? reloadKey,
  }) =>
      PluginPaneState(
        state: state ?? this.state,
        title: title ?? this.title,
        expanded: expanded ?? this.expanded,
        installSummary: installSummary ?? this.installSummary,
        installing: installing ?? this.installing,
        installProgress: installProgress ?? this.installProgress,
        errorBody: errorBody ?? this.errorBody,
        spec: spec ?? this.spec,
        reloadKey: reloadKey ?? this.reloadKey,
      );
}

typedef PluginResourceLoader = Future<PluginResource> Function(
    String scopeId, String resourceUri);
typedef PluginInstallRunner = Stream<double?> Function(String scopeId);

/// Begins OAuth for the scope's server; returns the authorizationUrl to
/// load in the pane webview (ext delta-36: host/mcp-apps/beginAuth).
typedef PluginBeginAuth = Future<String> Function(String scopeId);

/// Polls authorization; true once authorized (host/mcp-apps/authStatus).
typedef PluginAuthStatus = Future<bool> Function(String scopeId);

/// Completes OAuth with the params intercepted off the loopback redirect
/// (ext delta-38a: host/mcp-apps/completeAuth). Returns true once the hub
/// reports the server authorized.
typedef PluginCompleteAuth = Future<bool> Function(
    String scopeId, Map<String, String> params);

/// Unwired defaults: replaced by the hub RPC wiring (and by tests).
Future<PluginResource> _unwiredLoader(String scope, String uri) =>
    throw UnimplementedError('plugin resource loader not wired');
Stream<double?> _unwiredInstall(String scopeId) =>
    Stream.error(UnimplementedError('plugin install not wired'));

final pluginResourceLoaderProvider =
    Provider<PluginResourceLoader>((_) => _unwiredLoader);
final pluginInstallRunnerProvider =
    Provider<PluginInstallRunner>((_) => _unwiredInstall);

final pluginBeginAuthProvider = Provider<PluginBeginAuth>(
    (_) => (_) => throw UnimplementedError('plugin auth not wired'));
final pluginAuthStatusProvider = Provider<PluginAuthStatus>(
    (_) => (_) => throw UnimplementedError('plugin auth not wired'));
final pluginCompleteAuthProvider = Provider<PluginCompleteAuth>(
    (_) => (_, __) => throw UnimplementedError('plugin auth not wired'));

/// Loopback redirect the pane webview intercepts; nothing listens on this
/// address, the host parses the params and calls completeAuth (delta-38a).
const kMcpAppsRedirectUri = 'http://127.0.0.1/auth/callback';

/// Bridge messages from the sandboxed content (ui/* JSON-RPC over the
/// plugin-sandbox-rpc port). Wired to the hub when the RPC names land.
final pluginBridgeSinkProvider =
    Provider<void Function(String scopeId, String message)>(
        (_) => (_, __) {});

class PluginPaneController
    extends FamilyNotifier<PluginPaneState, String> {
  McpToolUiDescriptor? _descriptor;
  String? _serverName;
  String? _toolCallId;
  String? get serverName => _serverName;
  String? get toolCallId => _toolCallId;

  @override
  PluginPaneState build(String scopeId) {
    // No auto-load: every entry point (toolResult listener, tests) primes the
    // descriptor with load(descriptor: ...) before the pane is shown; an
    // automatic load here would double-fire the resource read.
    return const PluginPaneState();
  }

  /// (Re)loads the ui:// resource for this scope.
  Future<void> load(
      {McpToolUiDescriptor? descriptor,
      String? title,
      String? serverName,
      String? toolCallId}) async {
    if (descriptor != null) _descriptor = descriptor;
    if (serverName != null) _serverName = serverName;
    if (toolCallId != null) _toolCallId = toolCallId;
    final d = _descriptor;
    if (d == null) {
      state = state.copy(state: ReevPluginPaneState.empty);
      return;
    }
    state = state.copy(
        state: ReevPluginPaneState.loading,
        title: title ?? state.title,
        errorBody: null);
    try {
      final res = await ref.read(pluginResourceLoaderProvider)(arg, d.resourceUri);
      final meta = normalizeMcpAppResourceMeta(res.meta);
      state = state.copy(
        state: ReevPluginPaneState.ready,
        spec: PluginWebViewSpec(
          html: injectCspMeta(res.html, buildMcpAppsCsp(d.csp, meta)),
          csp: buildMcpAppsCsp(d.csp, meta),
          allow: buildMcpAppsIframeAllow(meta.permissions),
          portName: kPluginSandboxPortName,
          baseUrl: kPluginSandboxBaseUrl,
          reloadKey: state.reloadKey + 1,
          onBridgeMessage: (m) =>
              ref.read(pluginBridgeSinkProvider)(arg, m),
        ),
        reloadKey: state.reloadKey + 1,
      );
    } on PluginAuthRequired {
      final ok = await _authorize();
      if (ok) {
        await load();
      } else {
        state = state.copy(
            state: ReevPluginPaneState.error, errorBody: 'auth');
      }
    } on PluginNeedsInstall catch (e) {
      state = state.copy(
          state: ReevPluginPaneState.needsInstall,
          installSummary: e.installSummary);
    } on UnimplementedError {
      // Tests/fixtures without a transport: stay silent like the other hosts.
      state = state.copy(state: ReevPluginPaneState.empty);
    } catch (e) {
      state = state.copy(
          state: ReevPluginPaneState.error, errorBody: e.toString());
    }
  }

  /// Deliver a host->guest ui/* notification into the mounted webview.
  void deliverToGuest(String message) =>
      state.spec?.deliverToGuest?.call(message);

  /// In-webview OAuth (ext delta-38a): beginAuth's authorizationUrl loads
  /// in the pane webview; the navigation delegate intercepts the loopback
  /// redirect and completeAuth delivers the params to the hub.
  Future<bool> _authorize() async {
    try {
      final url = await ref.read(pluginBeginAuthProvider)(arg);
      final done = Completer<bool>();
      final timer = Timer(const Duration(minutes: 10), () {
        if (!done.isCompleted) done.complete(false);
      });
      state = state.copy(
        state: ReevPluginPaneState.ready,
        spec: PluginWebViewSpec.auth(
          url: url,
          onAuthRedirect: (params) async {
            if (done.isCompleted) return;
            try {
              done.complete(
                  await ref.read(pluginCompleteAuthProvider)(arg, params));
            } catch (_) {
              done.complete(false);
            }
          },
        ),
        reloadKey: state.reloadKey + 1,
      );
      final ok = await done.future;
      timer.cancel();
      return ok;
    } on UnimplementedError {
      return false;
    } catch (_) {
      return false;
    }
  }

  Future<void> install() async {
    state = state.copy(installing: true, installProgress: null);
    try {
      await for (final p in ref.read(pluginInstallRunnerProvider)(arg)) {
        state = state.copy(installProgress: p);
      }
      state = state.copy(installing: false, installProgress: null);
      await load();
    } catch (_) {
      state = state.copy(
          installing: false,
          state: ReevPluginPaneState.error,
          errorBody: 'install');
    }
  }

  void refresh() {
    state = state.copy(reloadKey: state.reloadKey + 1);
    load();
  }

  void toggleExpand() => state = state.copy(expanded: !state.expanded);
}

final pluginPaneProvider = NotifierProvider.family<PluginPaneController,
    PluginPaneState, String>(PluginPaneController.new);

/// The native sandboxed webview. JS is unrestricted *inside* the page (the
/// CSP meta constrains it); the only bridge is the sandbox RPC port and all
/// navigations away from the loaded document are denied.
Widget sandboxedPluginWebView(PluginWebViewSpec spec) {
  final controller = WebViewController();
  controller
    ..setJavaScriptMode(JavaScriptMode.unrestricted)
    ..setNavigationDelegate(NavigationDelegate(
      onNavigationRequest: (req) {
        if (spec.isAuth) {
          // OAuth: allow the provider's pages; intercept the loopback
          // redirect and hand the params to completeAuth (delta-38a).
          if (req.url.startsWith(kMcpAppsRedirectUri)) {
            spec.onAuthRedirect?.call(parseAuthRedirectParams(req.url));
            return NavigationDecision.prevent;
          }
          return NavigationDecision.navigate;
        }
        return req.url == spec.baseUrl || req.url.startsWith('data:')
            ? NavigationDecision.navigate
            : NavigationDecision.prevent;
      },
      onPageFinished: (_) {
        // Guest->host bridge: stock @mcp-ui SDKs call window.postMessage;
        // forward those calls onto the sandbox RPC port (delta-38b).
        if (!spec.isAuth) {
          controller.runJavaScript(buildGuestPostMessageShimJs(spec.portName));
        }
      },
    ));
  if (spec.isAuth) {
    controller.loadRequest(Uri.parse(spec.authUrl!));
  } else {
    controller
      ..addJavaScriptChannel(spec.portName,
          onMessageReceived: (m) => spec.onBridgeMessage(m.message))
      ..loadHtmlString(spec.html, baseUrl: spec.baseUrl);
  }
  // Host->guest channel: ui/* notifications are dispatched as the
  // contractual DOM event (delta-38b: MCP_APPS_UI_DOM_EVENT).
  spec.deliverToGuest = (message) {
    controller.runJavaScript(buildUiMessageDispatchJs(message));
  };
  return WebViewWidget(
      key: ValueKey('plugin-wv.${spec.reloadKey}'), controller: controller);
}

/// The pane: design chrome from reev_design around the injected webview.
class PluginPaneHost extends ConsumerWidget {
  const PluginPaneHost({
    super.key,
    required this.scopeId,
    this.title = '',
    this.sourceLabel,
    this.webViewBuilder = sandboxedPluginWebView,
    this.onClose,
  });

  final String scopeId;
  final String title;
  final String? sourceLabel;
  final PluginWebViewBuilder webViewBuilder;
  final VoidCallback? onClose;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(pluginPaneProvider(scopeId));
    final c = ref.read(pluginPaneProvider(scopeId).notifier);
    final r = context.r;
    return ReevPluginPane(
      state: s.state,
      title: s.title.isEmpty ? title : s.title,
      sourceLabel: sourceLabel,
      expanded: s.expanded,
      labels: ReevPluginPaneLabels(
        refreshLabel: r.pluginPaneRefresh,
        expandLabel: r.pluginPaneExpand,
        collapseLabel: r.pluginPaneCollapse,
        closeLabel: r.pluginPaneClose,
        sandboxLabel: r.pluginPaneSandbox,
        loadingTitle: r.pluginPaneLoadingTitle,
        progressLabel: r.pluginPaneProgress,
        installTitle: r.pluginPaneInstallTitle,
        installBody: r.pluginPaneInstallBody,
        installAction: r.pluginPaneInstall,
        installingLabel: r.pluginPaneInstalling,
        errorTitle: r.pluginPaneErrorTitle,
        retryLabel: r.pluginPaneRetry,
        emptyTitle: r.pluginPaneEmptyTitle,
      ),
      content: s.spec != null ? webViewBuilder(s.spec!) : null,
      installSummary: s.installSummary,
      installing: s.installing,
      installProgress: s.installProgress,
      errorBody: s.errorBody,
      onRefresh: c.refresh,
      onToggleExpand: c.toggleExpand,
      onClose: onClose,
      onInstall: c.install,
      onRetry: () => c.load(),
    );
  }
}
