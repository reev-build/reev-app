import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' as rs;
import 'package:url_launcher/url_launcher.dart';
import 'package:webview_flutter/webview_flutter.dart';

import '../l10n/app_localization.dart';

/// Hub HTTP base + bearer token for the `/api/v1/*` GET endpoints
/// (workspace-html, webview-proxy). Derived from the live WS transport; null
/// until connected. The token travels ONLY in the Authorization header,
/// never in a URL.
final hubHttpProvider = Provider<({Uri base, String token})?>((ref) {
  final t = ref.watch(rs.conversationTransportProvider);
  if (t is! rs.ReevWsConversationTransport) return null;
  final cfg = t.client.config;
  final scheme = cfg.uri.scheme == 'wss' ? 'https' : 'http';
  return (
    base: cfg.uri.replace(scheme: scheme, path: '', query: '', fragment: ''),
    token: cfg.token,
  );
});

/// What the web view actually loads for a displayed URL.
typedef FrameTarget = ({Uri uri, Map<String, String>? headers});

/// The hub's exact origin: scheme, host AND port all three.
///
/// The bearer token is a credential, so it is attached to a request only when
/// the request is going to the origin it was minted for. Matching on host and
/// port alone let an `https://` request to a plain-`http` hub's address carry
/// the token, and let any other scheme do the same. A loopback literal is not
/// special here: it is the hub's origin or it gets nothing.
bool isHubOrigin(Uri uri, Uri hubBase) =>
    uri.scheme == hubBase.scheme &&
    uri.host == hubBase.host &&
    uri.port == hubBase.port;

/// The schemes the embedded web view will follow.
///
/// The reference does not restrict which SITE you visit - external browsing is
/// the feature - but it does run its frames under a sandbox, and a sandboxed
/// frame cannot navigate the top level to a scheme of its choosing. A native
/// web view has no sandbox attribute, so the same rule has to be a navigation
/// policy: http(s) anywhere, every other scheme cancelled. `javascript:`,
/// `intent:`, `file:` and `content:` are how a page reaches something that is
/// not a web page, and none of them is a web page.
bool allowWebViewNavigation(Uri uri) =>
    uri.scheme == 'http' || uri.scheme == 'https';

bool _isLoopback(String host) {
  final h = host.replaceAll(RegExp(r'^\[|\]\$'), '').toLowerCase();
  return h == 'localhost' || h == '::1' || h.startsWith('127.');
}

/// Port of the original WebViewPane.resolveFrameUrl, adapted for a native
/// WebView: hub-relative paths and external sites resolve against the hub
/// (external via `/api/v1/webview-proxy?u=`, which drops X-Frame-Options/CSP
/// upstream); loopback URLs load directly. Hub URLs are loaded with a Bearer
/// header (merged-19 requires it); no token in any URL.
FrameTarget? resolveFrameUrl(String url, ({Uri base, String token})? hub) {
  Map<String, String>? authFor(Uri u) {
    if (hub == null) return null;
    if (isHubOrigin(u, hub.base)) {
      return {'Authorization': 'Bearer ${hub.token}'};
    }
    return null;
  }

  if (url.startsWith('/')) {
    if (hub == null) return null;
    final u = hub.base.resolve(url);
    return (uri: u, headers: authFor(u));
  }
  final parsed = Uri.tryParse(url);
  if (parsed == null ||
      (parsed.scheme != 'http' && parsed.scheme != 'https')) {
    return null;
  }
  if (_isLoopback(parsed.host)) {
    return (uri: parsed, headers: authFor(parsed));
  }
  if (hub == null) return (uri: parsed, headers: null);
  final proxied = hub.base
      .resolve('/api/v1/webview-proxy?u=${Uri.encodeComponent('$parsed')}');
  return (uri: proxied, headers: authFor(proxied));
}

/// Original WebViewPane.normalizeAddressInput: full http(s) URL passes
/// through, a bare domain gets https://, anything else is rejected.
String? normalizeAddressInput(String raw) {
  final value = raw.trim();
  if (value.isEmpty) return null;
  if (RegExp(r'^https?://', caseSensitive: false).hasMatch(value)) return value;
  if (RegExp(r'^[a-z0-9-]+(\.[a-z0-9-]+)+(/.*)?$', caseSensitive: false)
      .hasMatch(value)) {
    return 'https://$value';
  }
  return null;
}

/// Builds the native web view for [url]. Injectable: widget tests substitute a
/// fake because WebViewWidget needs a platform. [reloadKey] bumps force a full
/// reload (the original remounts the iframe).
typedef ReevWebViewBuilder = Widget Function(
    FrameTarget target, int reloadKey);

Widget _nativeWebView(FrameTarget target, int reloadKey) {
  final controller = WebViewController()
    // Scripts stay on, as in the reference: its sandbox is
    // "allow-scripts allow-forms allow-popups allow-modals", which runs script
    // while withholding same-origin. Set explicitly so this pane stops being
    // the only web view in the app that leaves the mode to the platform.
    ..setJavaScriptMode(JavaScriptMode.unrestricted)
    ..setNavigationDelegate(NavigationDelegate(
      onNavigationRequest: (request) {
        final uri = Uri.tryParse(request.url);
        if (uri == null || !allowWebViewNavigation(uri)) {
          return NavigationDecision.prevent;
        }
        return NavigationDecision.navigate;
      },
    ))
    ..loadRequest(target.uri, headers: target.headers ?? const {});
  return WebViewWidget(
      key: ValueKey('webview.$reloadKey.${target.uri}'),
      controller: controller);
}

/// Side-pane browser / interactive preview tab (original
/// app-shell/WebViewPane.tsx): pill URL bar with globe icon, reload and
/// open-external buttons over the web content; centred empty state until a
/// URL exists.
class BrowserPane extends ConsumerStatefulWidget {
  const BrowserPane({super.key, this.initialUrl, this.webViewBuilder});

  final String? initialUrl;

  /// Null in production code paths that tests cannot reach is fine; tests
  /// always pass a fake.
  final ReevWebViewBuilder? webViewBuilder;

  @override
  ConsumerState<BrowserPane> createState() => _BrowserPaneState();
}

class _BrowserPaneState extends ConsumerState<BrowserPane> {
  String? _url;
  int _reloadKey = 0;
  final _draft = TextEditingController();
  bool _editing = false;

  @override
  void initState() {
    super.initState();
    _url = widget.initialUrl == null || widget.initialUrl!.isEmpty
        ? null
        : widget.initialUrl;
  }

  /// A browser tab keeps its widget while its URL changes: the same tab is
  /// reused when a tool opens a new page (side_pane_tabs passes `tab.path` as
  /// initialUrl). initState alone left the pane showing the first URL forever,
  /// so the address bar and the web view both lied about where the tab was.
  @override
  void didUpdateWidget(BrowserPane old) {
    super.didUpdateWidget(old);
    String? target(String? raw) =>
        raw == null || raw.isEmpty ? null : raw;
    final next = target(widget.initialUrl);
    if (next == target(old.initialUrl)) return;
    setState(() {
      _url = next;
      _editing = false;
      // A new target is a new page: reload the view even when the string is
      // the one it already had.
      _reloadKey++;
      _draft.text = next ?? '';
    });
  }

  @override
  void dispose() {
    _draft.dispose();
    super.dispose();
  }

  void _navigate(String raw) {
    final normalized = normalizeAddressInput(raw);
    if (normalized == null) return;
    setState(() {
      _url = normalized;
      _editing = false;
      _reloadKey++;
    });
    _draft.text = normalized;
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final r = context.r;
    final url = _url;
    if (url == null) {
      // Original data-testid="web-view-pane-empty".
      return Center(
        key: const Key('webViewPaneEmpty'),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Container(
              width: 48,
              height: 48,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(16),
                color: colors.foreground.withValues(alpha: 0.05),
              ),
              child: Icon(Icons.language,
                  size: 24, color: colors.foregroundSubtle),
            ),
            const SizedBox(height: 10),
            Text(r.sidePaneWebViewEmpty,
                textAlign: TextAlign.center,
                style: t.sm.copyWith(color: colors.foregroundSubtle)),
          ]),
        ),
      );
    }
    if (!_editing && _draft.text != url) _draft.text = url;
    return Column(children: [
      // Pill URL bar (original: rounded-full, border, muted bg, blur card).
      Container(
        decoration: BoxDecoration(
          color: colors.card.withValues(alpha: 0.6),
          border: Border(
              bottom: BorderSide(color: colors.border.withValues(alpha: 0.4))),
        ),
        padding: const EdgeInsetsDirectional.symmetric(
            horizontal: 10, vertical: 8),
        child: Row(children: [
          Expanded(
            child: Container(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(999),
                border: Border.all(color: colors.border.withValues(alpha: 0.6)),
                color: colors.foreground.withValues(alpha: 0.04),
              ),
              padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: 12, vertical: 2),
              child: Row(children: [
                Icon(Icons.language,
                    size: 14, color: colors.foregroundSubtle),
                const SizedBox(width: 8),
                Expanded(
                  child: TextField(
                    key: const Key('webViewAddress'),
                    controller: _draft,
                    textDirection: TextDirection.ltr,
                    textInputAction: TextInputAction.go,
                    autocorrect: false,
                    enableSuggestions: false,
                    keyboardType: TextInputType.url,
                    style: t.xs.copyWith(color: colors.foreground),
                    onTap: () => _editing = true,
                    onSubmitted: _navigate,
                    decoration: InputDecoration(
                      isCollapsed: true,
                      border: InputBorder.none,
                      hintText: r.sidePaneWebViewAddressPlaceholder,
                      hintStyle:
                          t.xs.copyWith(color: colors.foregroundSubtle),
                    ),
                  ),
                ),
              ]),
            ),
          ),
          const SizedBox(width: 4),
          _BarButton(
            k: 'webViewReload',
            icon: Icons.refresh,
            label: r.sidePaneWebViewReload,
            onTap: () => setState(() => _reloadKey++),
          ),
          _BarButton(
            k: 'webViewOpenExternal',
            icon: Icons.open_in_new,
            label: r.sidePaneWebViewOpenExternal,
            onTap: () => launchUrl(Uri.parse(url),
                mode: LaunchMode.externalApplication),
          ),
        ]),
      ),
      Expanded(
        child: ColoredBox(
          color: colors.background,
          child: Builder(builder: (context) {
            final target = resolveFrameUrl(url, ref.watch(hubHttpProvider));
            if (target == null) {
              return Center(
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Text(r.sidePaneWebViewEmpty,
                      textAlign: TextAlign.center,
                      style: t.sm.copyWith(color: colors.foregroundSubtle)),
                ),
              );
            }
            return (widget.webViewBuilder ?? _nativeWebView)(
                target, _reloadKey);
          }),
        ),
      ),
    ]);
  }
}

/// 28px look, 48dp hit (original size-7 button, mobile hit-area ruling).
class _BarButton extends StatelessWidget {
  const _BarButton(
      {required this.k,
      required this.icon,
      required this.label,
      required this.onTap});
  final String k;
  final IconData icon;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Tooltip(
      message: label,
      child: Semantics(
        button: true,
        label: label,
        child: InkResponse(
          key: Key(k),
          onTap: onTap,
          radius: 24,
          child: SizedBox(
            width: 48,
            height: 48,
            child: Center(
              child: Icon(icon, size: 16, color: colors.foregroundSubtle),
            ),
          ),
        ),
      ),
    );
  }
}
