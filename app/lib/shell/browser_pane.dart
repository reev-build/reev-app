import 'dart:async';

import 'package:flutter/services.dart' show StandardMessageCodec;
import 'package:flutter/widgets.dart' show AndroidView;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import 'browser_channel.dart';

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

/// The agent browser's surface. Injectable because a platform view needs a
/// device: widget tests pass a fake.
typedef BrowserSurfaceBuilder = Widget Function(String workspaceKey);

/// The host's own WebView, attached through a platform view.
///
/// Not a second browser: the host creates one WebView per workspace and this
/// shows that one. Keyed by workspace only: a reload is the host's own command
/// on the same WebView, so it must not remount the surface.
Widget _platformSurface(String workspaceKey) => AndroidView(
      key: ValueKey('browserSurface.$workspaceKey'),
      viewType: 'reev/browser_surface',
      creationParams: {'workspaceKey': workspaceKey},
      creationParamsCodec: const StandardMessageCodec(),
    );

String? _nonEmpty(String? s) => s == null || s.isEmpty ? null : s;

/// Side-pane browser / interactive preview tab (original
/// app-shell/WebViewPane.tsx): pill URL bar with globe icon, reload and
/// open-external buttons over the web content; centred empty state until the
/// browser has a page.
///
/// What changed from the WebView-of-its-own version: the page is the agent's
/// page. The bar reads the host's current URL and writes to the host's
/// navigate, so the bar and the page cannot disagree, and there is exactly one
/// browser in the app.
class BrowserPane extends StatefulWidget {
  const BrowserPane({super.key, this.initialUrl, this.surfaceBuilder});

  final String? initialUrl;

  /// Null in production: tests substitute a fake, because a platform view
  /// cannot be created without a device.
  final BrowserSurfaceBuilder? surfaceBuilder;

  @override
  State<BrowserPane> createState() => _BrowserPaneState();
}

class _BrowserPaneState extends State<BrowserPane> {
  static const _pollInterval = Duration(milliseconds: 800);

  final BrowserChannel _browser = const BrowserChannel();
  final _draft = TextEditingController();
  Timer? _poll;
  String? _workspaceKey;
  String? _url;
  String? _error;
  String? _errorMessage;
  bool _supported = false;
  bool _editing = false;

  @override
  void initState() {
    super.initState();
    // The requested URL renders on the first frame. Waiting for the host's answer
    // would flash the empty state on every tab that already knows where it is going.
    _url = normalizeAddressInput(widget.initialUrl ?? '');
    _draft.text = widget.initialUrl ?? '';
    _boot();
  }

  /// A browser tab keeps its widget while its URL changes: the same tab is
  /// reused when a tool opens a new page (side_pane_tabs passes `tab.path` as
  /// initialUrl). initState alone left the pane showing the first URL forever,
  /// so the address bar and the page both lied about where the tab was.
  @override
  void didUpdateWidget(BrowserPane old) {
    super.didUpdateWidget(old);
    final next = _nonEmpty(widget.initialUrl);
    if (next == _nonEmpty(old.initialUrl)) return;
    if (next != null) _navigate(next);
  }

  @override
  void dispose() {
    _poll?.cancel();
    _draft.dispose();
    super.dispose();
  }

  Future<void> _boot() async {
    final s = await _browser.surface();
    if (!mounted) return;
    setState(() {
      _supported = s?.supported ?? false;
      _workspaceKey = s?.workspaceKey;
      // The host's URL wins only when it has one: on mount it usually has no page
      // yet, and clobbering the requested URL would drop the bar drawn for it.
      _url = _nonEmpty(s?.url) ?? _url;
    });
    if (!_supported) return;
    // The agent can drive the page while the pane is open, so the bar follows
    // the host rather than the other way round. Only runs with a live host.
    _poll?.cancel();
    _poll = Timer.periodic(_pollInterval, (_) => _refresh());
    final wanted = normalizeAddressInput(widget.initialUrl ?? '');
    // Navigate even when the bar already shows this URL: the seeding above is local
    // state, and the host has not been sent anywhere yet.
    if (wanted != null) await _navigate(wanted);
  }

  Future<void> _refresh() async {
    final key = _workspaceKey;
    if (!_supported || key == null) return;
    final s = await _browser.state(key);
    if (!mounted || s == null || !s.supported) return;
    final url = _nonEmpty(s.url);
    // Never clear the bar to nothing: an empty answer means "no page yet", not
    // "forget where this tab was pointed".
    if (url != null && url != _url) setState(() => _url = url);
  }

  Future<void> _navigate(String raw) async {
    final normalized = normalizeAddressInput(raw);
    if (normalized == null) return;
    setState(() {
      _url = normalized;
      _editing = false;
      _error = null;
      _errorMessage = null;
    });
    _draft.text = normalized;
    final key = _workspaceKey;
    if (!_supported || key == null) return;
    final s = await _browser.navigate(key, normalized);
    if (!mounted) return;
    setState(() {
      _error = s?.error;
      _errorMessage = s?.message;
      final landed = _nonEmpty(s?.url);
      if (landed != null) _url = landed;
    });
  }

  Future<void> _reload() async {
    setState(() {
      _error = null;
      _errorMessage = null;
    });
    final key = _workspaceKey;
    if (!_supported || key == null) return;
    await _browser.reload(key);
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
    final key = _workspaceKey;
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
            onTap: _reload,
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
          child: _error != null
              ? Center(
                  child: Padding(
                    padding: const EdgeInsets.all(24),
                    child: Text(
                      _errorMessage ?? r.sidePaneWebViewEmpty,
                      key: const Key('webViewError'),
                      textAlign: TextAlign.center,
                      style: t.sm.copyWith(color: colors.foregroundSubtle),
                    ),
                  ),
                )
              : key == null
                  ? Center(
                      child: Padding(
                        padding: const EdgeInsets.all(24),
                        child: Text(r.sidePaneWebViewEmpty,
                            textAlign: TextAlign.center,
                            style:
                                t.sm.copyWith(color: colors.foregroundSubtle)),
                      ),
                    )
                  : (widget.surfaceBuilder ?? _platformSurface)(key),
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
