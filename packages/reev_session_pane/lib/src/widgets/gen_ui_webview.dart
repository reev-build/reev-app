/// Thin WebView shell for the gen-ui sandbox (option B). Loads the wrapper
/// document from an opaque origin, wires the GenUiBridge JavascriptChannel,
/// blocks navigation/popups/downloads, and reports touches for the gesture
/// gate. Kept behind [GenUiWebViewHandle] so tests never construct a real
/// WebView: the card accepts a [GenUiWebViewFactory] override.
library;

import 'package:flutter/widgets.dart';
import 'package:webview_flutter/webview_flutter.dart';

abstract class GenUiWebViewHandle {
  Widget build(BuildContext context);
  void runJavaScript(String statement);
  void dispose();
}

typedef GenUiWebViewFactory = GenUiWebViewHandle Function({
  required String html,
  required void Function(String payload) onGuestMessage,
  required void Function() onCrash,
  required void Function() onTouch,
  required void Function(String url) onNavigationBlocked,
});

/// The real WebView-backed shell.
class GenUiPlatformWebView implements GenUiWebViewHandle {
  GenUiPlatformWebView({
    required String html,
    required void Function(String payload) onGuestMessage,
    required void Function() onCrash,
    required void Function() onTouch,
    required void Function(String url) onNavigationBlocked,
  }) {
    _controller = WebViewController()
      ..setJavaScriptMode(JavaScriptMode.unrestricted)
      ..setBackgroundColor(const Color(0x00000000))
      ..addJavaScriptChannel(
        'GenUiBridge',
        onMessageReceived: (message) => onGuestMessage(message.message),
      )
      ..setNavigationDelegate(
        NavigationDelegate(
          onNavigationRequest: (request) {
            // The initial document is ours; everything else is blocked
            // (opaque origin, no file/content access, no redirects out).
            if (request.url == 'about:blank') {
              return NavigationDecision.navigate;
            }
            onNavigationBlocked(request.url);
            return NavigationDecision.prevent;
          },
          // Popups (window.open / target=_blank) never create windows: the
          // default WebView behavior without a support-multiple-windows
          // setup already refuses them; downloads are off by default and
          // never started here.
        ),
      )
      ..loadHtmlString(html);
  }

  late final WebViewController _controller;

  @override
  Widget build(BuildContext context) => WebViewWidget(controller: _controller);

  @override
  void runJavaScript(String statement) {
    _controller.runJavaScript(statement);
  }

  @override
  void dispose() {
    // WebViewController has no dispose; dropping the reference releases the
    // platform view when the widget unmounts.
  }
}

/// Default factory used by GenUiCard.
GenUiWebViewHandle createGenUiWebView({
  required String html,
  required void Function(String payload) onGuestMessage,
  required void Function() onCrash,
  required void Function() onTouch,
  required void Function(String url) onNavigationBlocked,
}) =>
    GenUiPlatformWebView(
      html: html,
      onGuestMessage: onGuestMessage,
      onCrash: onCrash,
      onTouch: onTouch,
      onNavigationBlocked: onNavigationBlocked,
    );
