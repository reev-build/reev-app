// A WebView platform for the test VM, swapped in through webview_flutter's own
// platform interface rather than through a seam in our code.
//
// The card's WebView is the one thing the test VM cannot build: there is no
// platform implementation registered, so `WebViewController()` throws and the
// card falls back to its error state. webview_flutter exposes
// `WebViewPlatform.instance` for exactly this, so a test can register a fake and
// the card mounts in its content state with no field added to any production
// type and nothing for a later reader to work around.
//
// The fake records the HTML it was handed, so a test can prove the card loaded
// its document rather than only that it exists.
import 'package:flutter/widgets.dart';
import 'package:webview_flutter_platform_interface/webview_flutter_platform_interface.dart';

class FakeWebViewPlatform extends WebViewPlatform {
  /// Every document loaded through this platform, in order.
  final List<String> loaded = [];

  @override
  PlatformWebViewController createPlatformWebViewController(
          PlatformWebViewControllerCreationParams params) =>
      FakeWebViewController(this);

  @override
  PlatformWebViewWidget createPlatformWebViewWidget(
          PlatformWebViewWidgetCreationParams params) =>
      FakeWebViewWidget(params);

  @override
  PlatformNavigationDelegate createPlatformNavigationDelegate(
          PlatformNavigationDelegateCreationParams params) =>
      FakeNavigationDelegate(params);
}

class FakeWebViewController extends PlatformWebViewController {
  // ignore: invalid_use_of_protected_member
  FakeWebViewController(this.platform) : super.implementation(
            const PlatformWebViewControllerCreationParams(),
          );

  final FakeWebViewPlatform platform;
  String? html;
  JavaScriptMode? mode;
  Color? background;
  final List<String> channels = [];

  @override
  Future<void> loadHtmlString(String html, {String? baseUrl}) async {
    this.html = html;
    platform.loaded.add(html);
  }

  @override
  Future<void> runJavaScript(String javaScript) async {}

  @override
  Future<void> setJavaScriptMode(JavaScriptMode javaScriptMode) async =>
      mode = javaScriptMode;

  @override
  Future<void> setBackgroundColor(Color color) async => background = color;

  @override
  Future<void> addJavaScriptChannel(
      JavaScriptChannelParams javaScriptChannelParams) async {
    channels.add(javaScriptChannelParams.name);
  }

  @override
  Future<void> setPlatformNavigationDelegate(
      PlatformNavigationDelegate handler) async {}
}

class FakeNavigationDelegate extends PlatformNavigationDelegate {
  // ignore: invalid_use_of_protected_member
  FakeNavigationDelegate(PlatformNavigationDelegateCreationParams params)
      : super.implementation(params);

  /// The card's delegate is the one callback it sets, and the base class
  /// answers an unset one with UnimplementedError, which the card turns into its
  /// error frame. Recording it keeps the card in its content state and leaves
  /// the navigation rule itself to the pane's own test.
  NavigationRequestCallback? onNavigationRequest;

  @override
  Future<void> setOnNavigationRequest(
      NavigationRequestCallback onNavigationRequest) async {
    this.onNavigationRequest = onNavigationRequest;
  }
}

class FakeWebViewWidget extends PlatformWebViewWidget {
  // ignore: invalid_use_of_protected_member
  FakeWebViewWidget(PlatformWebViewWidgetCreationParams params)
      : super.implementation(params);

  @override
  Widget build(BuildContext context) => Container(
        key: const Key('fake-webview'),
        color: const Color(0xFF20242B),
      );
}
