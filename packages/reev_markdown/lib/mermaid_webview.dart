// Production MermaidWorker: ONE lazily-created, 1x1 hidden WebView with the
// bundled mermaid 11.17.2 page (assets/mermaid/). Import separately:
//   import 'package:reev_markdown/mermaid_webview.dart';
//
// Usage (the app wires this once in shell/mermaid_wiring.dart):
//   final worker = MermaidWebViewWorker();
//   final svc = MermaidService(workerFactory: () => worker);
//   // place ONCE near the app root (inside a Stack):
//   MermaidWebViewHost(worker: worker)
//
// Status: wired in the app (mermaidWorkerProvider / ReevMermaidHost) and the
// wiring path is covered by app/test/mermaid_wiring_test.dart with a fake
// worker. NOT exercised on a device (no emulator in this environment): real
// WebView rendering is unverified. The page itself (assets/mermaid/index.html)
// was verified in headless Chromium for 8 diagram types (mermaid-selftest.png).
import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';
import 'package:webview_flutter/webview_flutter.dart';

import 'src/mermaid.dart';

class MermaidWebViewWorker extends ChangeNotifier implements MermaidWorker {
  WebViewController? _c;
  bool _active = false;
  Completer<void>? _ready;
  final _pending = <String, Completer<MermaidOutput>>{};
  int _seq = 0;
  bool _loaded = false;

  bool get active => _active;
  WebViewController? get controller => _c;

  void _ensure() {
    if (_c != null) return;
    _active = true;
    _ready = Completer<void>();
    final c = WebViewController()
      ..setJavaScriptMode(JavaScriptMode.unrestricted)
      ..setBackgroundColor(const Color(0x00000000))
      ..addJavaScriptChannel(
        'ReevMermaid',
        onMessageReceived: (m) => _onMessage(m.message),
      )
      ..setNavigationDelegate(
        NavigationDelegate(
          // Allow only the initial local page load; block every later navigation.
          onNavigationRequest: (r) {
            if (!_loaded) {
              _loaded = true;
              return NavigationDecision.navigate;
            }
            return NavigationDecision.prevent;
          },
        ),
      )
      ..loadFlutterAsset('packages/reev_markdown/assets/mermaid/index.html');
    _c = c;
    notifyListeners();
  }

  void _onMessage(String raw) {
    final j = jsonDecode(raw) as Map<String, dynamic>;
    if (j['ready'] == true) {
      if (!(_ready?.isCompleted ?? true)) _ready!.complete();
      return;
    }
    final c = _pending.remove(j['id']);
    if (c == null) return;
    if (j['ok'] == true) {
      c.complete(
        MermaidOutput(
          png: Uint8List.fromList(base64Decode(j['png'] as String)),
          svg: j['svg'] as String?,
          width: (j['w'] as num?)?.toDouble(),
          height: (j['h'] as num?)?.toDouble(),
        ),
      );
    } else {
      c.completeError(
        MermaidRenderException((j['error'] ?? 'render failed').toString()),
      );
    }
  }

  @override
  Future<MermaidOutput> render(
    String code, {
    required Map<String, String> themeVariables,
  }) async {
    _ensure();
    await _ready!.future.timeout(const Duration(seconds: 8));
    final id = 'j${_seq++}';
    final done = Completer<MermaidOutput>();
    _pending[id] = done;
    // code and vars travel as JSON string literals: never string-concatenated source.
    await _c!.runJavaScript(
      'reevRender(${jsonEncode(id)}, ${jsonEncode(code)}, ${jsonEncode(themeVariables)});',
    );
    return done.future;
  }

  @override
  // ignore: must_call_super
  Future<void> dispose() async {
    for (final p in _pending.values) {
      if (!p.isCompleted)
        p.completeError(MermaidRenderException('worker disposed'));
    }
    _pending.clear();
    _c = null;
    _active = false;
    _ready = null;
    _loaded = false;
    notifyListeners(); // host removes the WebView (frees the Android renderer); worker stays reusable
  }
}

/// 1x1 transparent overlay that keeps the worker WebView attached while active.
class MermaidWebViewHost extends StatelessWidget {
  const MermaidWebViewHost({super.key, required this.worker});
  final MermaidWebViewWorker worker;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: worker,
    builder: (c, _) => worker.active && worker.controller != null
        ? IgnorePointer(
            child: SizedBox(
              width: 1,
              height: 1,
              child: WebViewWidget(controller: worker.controller!),
            ),
          )
        : const SizedBox.shrink(),
  );
}
