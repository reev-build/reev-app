import 'package:flutter/services.dart';

/// One answer from the host's browser channel.
///
/// [supported] is false when no browser host is attached (unit tests, or the
/// engine has not started). Every other field is then absent, and the pane
/// renders without a surface instead of throwing.
class BrowserSurface {
  const BrowserSurface({
    this.supported = false,
    this.workspaceKey,
    this.url,
    this.title,
    this.error,
    this.message,
  });

  final bool supported;
  final String? workspaceKey;
  final String? url;
  final String? title;

  /// `navigation_blocked` when the host refused the URL (a private or loopback
  /// host, or a scheme that is not http(s)), `execution_error` otherwise.
  final String? error;
  final String? message;

  static BrowserSurface? from(Map<String, dynamic>? m) => m == null
      ? null
      : BrowserSurface(
          supported: m['supported'] == true,
          workspaceKey: m['workspaceKey'] as String?,
          url: m['url'] as String?,
          title: m['title'] as String?,
          error: m['error'] as String?,
          message: m['message'] as String?,
        );
}

/// The pane's half of the agent browser: which surface to show, where to send
/// it, and where it currently is.
///
/// This deliberately has no "open a browser" call: the pane shows the WebView
/// the agent drives. A second browser in the app is the defect this replaces.
class BrowserChannel {
  const BrowserChannel([this.ch = const MethodChannel('reev/browser')]);

  final MethodChannel ch;

  Future<BrowserSurface?> surface() async =>
      BrowserSurface.from(await _invoke('surface'));

  Future<BrowserSurface?> state(String workspaceKey) async => BrowserSurface.from(
      await _invoke('state', {'workspaceKey': workspaceKey}));

  Future<BrowserSurface?> navigate(String workspaceKey, String url) async =>
      BrowserSurface.from(await _invoke(
          'navigate', {'workspaceKey': workspaceKey, 'url': url}));

  Future<BrowserSurface?> reload(String workspaceKey) async =>
      BrowserSurface.from(await _invoke('reload', {'workspaceKey': workspaceKey}));

  Future<Map<String, dynamic>?> _invoke(String method,
      [Map<String, dynamic>? args]) async {
    try {
      final r = await ch.invokeMethod<Map<dynamic, dynamic>>(method, args);
      return r?.map((k, v) => MapEntry('$k', v));
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }
}
