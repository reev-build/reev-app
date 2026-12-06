import 'dart:typed_data';

import 'package:flutter/services.dart' show MethodChannel;
import 'package:material_ui/material_ui.dart';

/// The labels the PDF page controls show. Built from the catalog at the mount
/// site (codeViewerPdf*) rather than defaulted here, so the words are the app's
/// translated ones and not a second set of English literals.
class PdfRenderLabels {
  const PdfRenderLabels({
    required this.previousPage,
    required this.nextPage,
    required this.pageInput,
    required this.zoomIn,
    required this.zoomOut,
    required this.loading,
    required this.loadError,
  });

  final String previousPage;
  final String nextPage;
  final String pageInput;
  final String zoomIn;
  final String zoomOut;
  final String loading;
  final String loadError;
}

/// The native half of the viewer: a MethodChannel to Android's own
/// `android.graphics.pdf.PdfRenderer`.
///
/// Deliberately not pdfrx: that package brings a bundled libpdfium (about
/// 6.3 MB per ABI) and a native-assets build that needs clang, and the app is
/// Android-only, where the platform already renders PDF pages. Nothing here
/// needs a text layer: the reference's viewer offers previous/next, a page
/// number and zoom, which is what this exposes.
abstract class PdfRenderChannel {
  /// Opens [path] and returns its page count. Replaces any open document.
  Future<int> open(String path);

  /// Renders page [index] (0-based) at [widthPx] wide and returns PNG bytes.
  Future<Uint8List?> render(int index, int widthPx);

  /// Releases the native renderer. Must be called: PdfRenderer holds a file
  /// descriptor.
  Future<void> close();
}

/// The real channel. `reev/pdf` is implemented by ReevPdfPlugin on Android.
class MethodChannelPdfRender implements PdfRenderChannel {
  const MethodChannelPdfRender([
    this.channel = const MethodChannel('reev/pdf'),
  ]);

  final MethodChannel channel;

  @override
  Future<int> open(String path) async =>
      await channel.invokeMethod<int>('open', {'path': path}) ?? 0;

  @override
  Future<Uint8List?> render(int index, int widthPx) => channel
      .invokeMethod<Uint8List>('render', {'index': index, 'width': widthPx});

  @override
  Future<void> close() async {
    await channel.invokeMethod<void>('close');
  }
}

/// A PDF page view drawn from bitmaps the platform renderer produces.
///
/// One page is rendered at a time and kept: zoom scales the cached bitmap
/// instead of re-rendering it, because a re-render on every zoom step would
/// make the picture flicker and cost a native call per frame. Moving to another
/// page renders that page; coming back to a page renders it again, which is the
/// trade that keeps exactly one bitmap in memory.
class PdfRenderPreview extends StatefulWidget {
  const PdfRenderPreview({
    super.key,
    required this.path,
    required this.labels,
    this.renderer = const MethodChannelPdfRender(),
    this.renderWidth = 1400,
  });

  final String path;
  final PdfRenderLabels labels;
  final PdfRenderChannel renderer;

  /// Width in pixels a page is rendered at. The bitmap is scaled to the pane,
  /// so this is a quality choice, not a layout one.
  final int renderWidth;

  @override
  State<PdfRenderPreview> createState() => _PdfRenderPreviewState();
}

class _PdfRenderPreviewState extends State<PdfRenderPreview> {
  final _pageField = TextEditingController(text: '1');
  int _count = 0;
  int _page = 1;
  int _renderedPage = 0;
  Uint8List? _bytes;
  Object? _error;
  double _zoom = 1;

  @override
  void initState() {
    super.initState();
    _open();
  }

  @override
  void dispose() {
    // Fire and forget: the widget is going away and the native renderer holds a
    // file descriptor until it is told to let go.
    widget.renderer.close();
    _pageField.dispose();
    super.dispose();
  }

  Future<void> _open() async {
    try {
      final count = await widget.renderer.open(widget.path);
      if (!mounted) return;
      setState(() => _count = count);
      if (count > 0) await _show(1);
    } catch (e) {
      if (!mounted) return;
      setState(() => _error = e);
    }
  }

  /// Shows [page], rendering it only when the cached bitmap is another page.
  Future<void> _show(int page) async {
    if (_count == 0) return;
    final target = page.clamp(1, _count);
    if (target != _renderedPage) {
      final bytes = await widget.renderer.render(
        target - 1,
        widget.renderWidth,
      );
      if (!mounted) return;
      setState(() {
        _bytes = bytes;
        _renderedPage = target;
      });
    }
    if (!mounted) return;
    setState(() {
      _page = target;
      _pageField.text = '$target';
    });
  }

  void _zoomBy(double factor) {
    // No render call here on purpose: zoom scales the bitmap already held.
    setState(() => _zoom = (_zoom * factor).clamp(0.5, 4.0));
  }

  @override
  Widget build(BuildContext context) {
    final th = Theme.of(context);
    final l = widget.labels;
    if (_error != null) {
      // The same shape the pdfrx viewer used for its failure surface: a centred
      // line of the app's own words, not the exception.
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Text(
            l.loadError,
            key: const ValueKey('pdf-error'),
            textAlign: TextAlign.center,
          ),
        ),
      );
    }
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Material(
          color: th.colorScheme.surfaceContainer,
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                IconButton(
                  key: const ValueKey('pdf-prev'),
                  tooltip: l.previousPage,
                  onPressed: _page > 1 ? () => _show(_page - 1) : null,
                  icon: Icon(rtl ? Icons.chevron_right : Icons.chevron_left),
                ),
                SizedBox(
                  width: 56,
                  child: TextField(
                    key: const ValueKey('pdf-page-field'),
                    controller: _pageField,
                    textAlign: TextAlign.center,
                    keyboardType: TextInputType.number,
                    decoration: InputDecoration(
                      isDense: true,
                      labelText: l.pageInput,
                    ),
                    onSubmitted: (v) {
                      final n = int.tryParse(v.trim());
                      if (n != null) _show(n);
                    },
                  ),
                ),
                Text(' / $_count', key: const ValueKey('pdf-page-count')),
                IconButton(
                  key: const ValueKey('pdf-next'),
                  tooltip: l.nextPage,
                  onPressed: _page < _count ? () => _show(_page + 1) : null,
                  icon: Icon(rtl ? Icons.chevron_left : Icons.chevron_right),
                ),
                const SizedBox(width: 12),
                IconButton(
                  key: const ValueKey('pdf-zoom-out'),
                  tooltip: l.zoomOut,
                  onPressed: () => _zoomBy(1 / 1.25),
                  icon: const Icon(Icons.zoom_out),
                ),
                IconButton(
                  key: const ValueKey('pdf-zoom-in'),
                  tooltip: l.zoomIn,
                  onPressed: () => _zoomBy(1.25),
                  icon: const Icon(Icons.zoom_in),
                ),
              ],
            ),
          ),
        ),
        Expanded(
          child: _bytes == null
              ? Center(
                  child: Semantics(
                    liveRegion: true,
                    child: Text(widget.labels.loading),
                  ),
                )
              : SingleChildScrollView(
                  scrollDirection: Axis.vertical,
                  child: SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Transform.scale(
                      scale: _zoom,
                      alignment: Alignment.topCenter,
                      child: Image.memory(
                        _bytes!,
                        key: const ValueKey('pdf-page-image'),
                        fit: BoxFit.contain,
                        gaplessPlayback: true,
                      ),
                    ),
                  ),
                ),
        ),
      ],
    );
  }
}
