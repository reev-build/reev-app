/// Builds the full HTML document that wraps a model-written fragment:
/// CSP meta (the 7 static CDN domains, connect-src 'none'), the injected
/// postMessage shim emulating the MCP AppBridge transport, a size reporter,
/// and theme bootstrapping. Pure string building: fully testable.
library;

import 'dart:convert';

import 'gen_ui_contract.dart';

/// Content Security Policy for the sandboxed page (spec v2: scripts/styles/
/// fonts only from the 7 static CDNs, no connect domains).
String genUiContentSecurityPolicy() {
  final domains = genUiStaticDomains.map((d) => 'https://$d').join(' ');
  return "default-src 'none'; "
      "script-src 'unsafe-inline' $domains; "
      "style-src 'unsafe-inline' $domains; "
      "font-src $domains; "
      "img-src data: https:; "
      "connect-src 'none'; "
      "frame-src 'none'; "
      "object-src 'none'; "
      "base-uri 'none'; "
      "form-action 'none'";
}

/// The injected adapter. The guest (MCP ext-apps App) talks JSON-RPC to
/// window.parent via postMessage; a top-level WebView has no parent frame,
/// so the shim replaces window.parent/window.top with an object forwarding
/// to the Flutter JavascriptChannel, and dispatches host messages back as
/// window 'message' events. It also exposes window.zcode.openExternal,
/// mapped onto ui/open-link, and reports content size for fragments that
/// do not run the SDK.
const genUiShimScript = r'''
(function () {
  if (window.__genUiShim) return;
  var pending = [];
  var ready = false;
  function toHost(message) {
    try {
      GenUiBridge.postMessage(JSON.stringify(message));
    } catch (e) { /* channel detached */ }
  }
  var fakeParent = {
    postMessage: function (message, origin) { toHost(message); }
  };
  try { window.parent = fakeParent; } catch (e) {}
  try { window.top = fakeParent; } catch (e) {}
  var pendingId = 0;
  window.zcode = window.zcode || {};
  window.zcode.openExternal = function (args) {
    pendingId += 1;
    toHost({ jsonrpc: '2.0', id: 'zcode-link-' + pendingId,
             method: 'ui/open-link', params: { url: args && args.href } });
  };
  window.__genUiShim = {
    // Host -> guest: called from Flutter with one JSON-RPC envelope.
    deliver: function (json) {
      var data;
      try { data = JSON.parse(json); } catch (e) { return; }
      window.dispatchEvent(new MessageEvent('message', { data: data }));
    }
  };
  // Size reporting for fragments without the SDK (the SDK sends its own
  // ui/notifications/size-changed; duplicates only re-clamp the same value).
  var lastHeight = 0;
  function reportSize() {
    var h = Math.max(
      document.body ? document.body.scrollHeight : 0,
      document.documentElement ? document.documentElement.scrollHeight : 0);
    if (h > 0 && h !== lastHeight) {
      lastHeight = h;
      toHost({ jsonrpc: '2.0', method: 'ui/notifications/size-changed',
               params: { height: h } });
    }
  }
  if (typeof ResizeObserver === 'function') {
    new ResizeObserver(reportSize).observe(document.documentElement);
  }
  window.addEventListener('load', function () {
    reportSize();
    // Plain fragments never run the SDK handshake; mark the host ready
    // through a synthetic initialized notification when no SDK speaks up.
    setTimeout(function () {
      if (!ready) {
        toHost({ jsonrpc: '2.0', method: 'ui/notifications/initialized' });
      }
    }, 250);
  });
  // Track SDK liveness: the real SDK posts ui/initialize itself.
  var originalDispatch = window.dispatchEvent.bind(window);
  window.__genUiShim.markSdkReady = function () { ready = true; };
})();
''';

/// HTML-escapes text embedded in the document head.
String _escapeHtml(String value) => value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');

/// The full sandboxed document.
String buildGenUiWrapperHtml({
  required String fragment,
  required String theme,
  required TextDirectionLike direction,
  required Map<String, String> styleVariables,
  String? title,
}) {
  final dir = switch (direction) {
    TextDirectionLike.rtl => 'rtl',
    TextDirectionLike.ltr => 'ltr',
    TextDirectionLike.auto => 'auto',
  };
  final vars = styleVariables.entries
      .map((e) => '${e.key}: ${e.value};')
      .join(' ');
  final buffer = StringBuffer()
    ..write('<!DOCTYPE html><html dir="$dir"><head>'
        '<meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width, initial-scale=1">'
        '<meta http-equiv="Content-Security-Policy" content="${genUiContentSecurityPolicy()}">'
        '<title>${_escapeHtml(title ?? '')}</title>'
        '<style>html,body{margin:0;padding:0;background:transparent;}'
        ':root{$vars}</style>'
        '<script data-theme-bootstrap>document.documentElement.dataset.theme="$theme";</script>'
        '<script>$genUiShimScript</script>'
        '</head><body>')
    ..write(fragment)
    ..write('</body></html>');
  return buffer.toString();
}

enum TextDirectionLike { ltr, rtl, auto }

/// JS statement delivering one host->guest envelope through the shim.
String genUiDeliverStatement(String jsonEnvelope) =>
    'window.__genUiShim && window.__genUiShim.deliver(${jsonEncode(jsonEnvelope)});';
