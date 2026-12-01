import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:webview_flutter/webview_flutter.dart';

import 'host.dart';
import 'link_safety.dart';

/// 192 KiB raw -> 256 KiB base64 per channel call (design: <= 256 KB chunks).
const docChunkRawBytes = 192 * 1024;

Iterable<String> chunkBase64(Uint8List b, {int chunk = docChunkRawBytes}) sync* {
  for (var i = 0; i < b.length; i += chunk) {
    yield base64Encode(Uint8List.sublistView(b, i, i + chunk > b.length ? b.length : i + chunk));
  }
}

sealed class DocWebEvent {}

class DocWebReady extends DocWebEvent {}

class DocWebRendered extends DocWebEvent {}

class DocWebError extends DocWebEvent {
  DocWebError(this.message);
  final String message;
}

class DocWebOpenUrl extends DocWebEvent {
  DocWebOpenUrl(this.url);
  final String url;
}

/// Parse a page message; links are re-sanitized on this side (second line of
/// defense behind the page's own filter). Unknown / unsafe messages -> null.
DocWebEvent? parseDocMessage(String raw) {
  try {
    final j = jsonDecode(raw);
    if (j is! Map) return null;
    switch (j['type']) {
      case 'ready':
        return DocWebReady();
      case 'rendered':
        return DocWebRendered();
      case 'error':
        return DocWebError('${j['error'] ?? 'render failed'}');
      case 'openUrl':
        final u = sanitizeDocumentHref(j['url']);
        return u == null || u.startsWith('#') ? null : DocWebOpenUrl(u);
    }
  } catch (_) {}
  return null;
}

/// DOCX / PPTX viewer: one WebView on bundled docx-preview / pptx-renderer
/// (assets/docview). JS only, CSP blocks all network, every navigation after
/// the first load is refused, and the file arrives in base64 chunks.
/// Status: compiled/analysed only; NOT run on a device. The page itself is
/// verified in headless Chromium (docview-selftest.png).
class OfficeWebPreview extends StatefulWidget {
  const OfficeWebPreview({
    super.key,
    required this.kind,
    required this.bytes,
    this.dark = false,
    this.background,
    this.foreground,
    this.onOpenUrl,
    this.labels = const DocPreviewLabels(),
  });
  final DocPreviewKind kind; // docx or pptx
  final Uint8List bytes;
  final bool dark;
  final Color? background, foreground;
  final void Function(String url)? onOpenUrl;
  final DocPreviewLabels labels;
  @override
  State<OfficeWebPreview> createState() => _OfficeWebPreviewState();
}

class _OfficeWebPreviewState extends State<OfficeWebPreview> {
  late final WebViewController _c;
  bool _loaded = false, _rendered = false, _sent = false;
  String? _error;

  static String _css(Color c) => '#${(c.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0')}';

  @override
  void initState() {
    super.initState();
    assert(widget.kind == DocPreviewKind.docx || widget.kind == DocPreviewKind.pptx);
    _c = WebViewController()
      ..setJavaScriptMode(JavaScriptMode.unrestricted)
      ..addJavaScriptChannel('ReevDoc', onMessageReceived: (m) => _onMessage(m.message))
      ..setNavigationDelegate(NavigationDelegate(
        onNavigationRequest: (r) {
          if (!_loaded) {
            _loaded = true;
            return NavigationDecision.navigate;
          }
          return NavigationDecision.prevent;
        },
      ))
      ..loadFlutterAsset('packages/reev_doc_preview/assets/docview/index.html');
  }

  void _onMessage(String raw) {
    final e = parseDocMessage(raw);
    switch (e) {
      case DocWebReady():
        if (!_sent) {
          _sent = true;
          _send();
        }
      case DocWebRendered():
        if (mounted) setState(() => _rendered = true);
      case DocWebError(:final message):
        if (mounted) setState(() => _error = message);
      case DocWebOpenUrl(:final url):
        widget.onOpenUrl?.call(url);
      case null:
        break;
    }
  }

  Future<void> _send() async {
    try {
      final th = Theme.of(context);
      final bg = widget.background ?? th.colorScheme.surface;
      final fg = widget.foreground ?? th.colorScheme.onSurface;
      final opts = jsonEncode({'bg': _css(bg), 'fg': _css(fg), 'dark': widget.dark});
      await _c.runJavaScript('reevDocBegin(${jsonEncode(widget.kind.name)}, ${widget.bytes.length}, $opts);');
      for (final c in chunkBase64(widget.bytes)) {
        if (!mounted) return;
        await _c.runJavaScript('reevDocChunk(${jsonEncode(c)});');
      }
      if (mounted) await _c.runJavaScript('reevDocEnd();');
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_error != null) {
      return Center(child: Padding(padding: const EdgeInsets.all(16), child: Text(widget.labels.loadError)));
    }
    return Stack(children: [
      Positioned.fill(child: WebViewWidget(controller: _c)),
      if (!_rendered) Positioned.fill(child: ColoredBox(color: Theme.of(context).colorScheme.surface, child: Center(child: Text(widget.labels.loading)))),
    ]);
  }
}
