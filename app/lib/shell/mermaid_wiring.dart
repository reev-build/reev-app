import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_markdown/mermaid_webview.dart';
import 'package:reev_markdown/reev_markdown.dart';

/// The one hidden worker WebView shared by every mermaid render in the app.
/// The WebView itself is created lazily on the first render (see
/// MermaidWebViewWorker); this provider only holds the reusable handle.
final mermaidWorkerProvider = Provider<MermaidWebViewWorker>((ref) {
  final w = MermaidWebViewWorker();
  ref.onDispose(w.dispose);
  return w;
});

/// Injectable seam between the service and the production worker: widget
/// tests override this with a fake worker to prove the wiring path.
final mermaidWorkerFactoryProvider = Provider<MermaidWorker Function()>(
  (ref) => () => ref.read(mermaidWorkerProvider),
);

/// Queue/cache/budget service handed to every markdown context.
final mermaidServiceProvider = Provider<MermaidService>((ref) {
  final s = MermaidService(workerFactory: ref.watch(mermaidWorkerFactoryProvider));
  ref.onDispose(s.dispose);
  return s;
});

/// Keeps the worker's 1x1 WebView attached while a render is active.
/// Placed once in the app builder, above the navigator.
class ReevMermaidHost extends ConsumerWidget {
  const ReevMermaidHost({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) => Stack(
    children: [
      child,
      MermaidWebViewHost(worker: ref.watch(mermaidWorkerProvider)),
    ],
  );
}
