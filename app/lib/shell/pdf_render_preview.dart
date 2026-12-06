import 'dart:typed_data';

import 'package:flutter/services.dart' show MethodChannel, PlatformException;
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
    required this.failed,
    required this.noData,
  });

  final String previousPage;
  final String nextPage;
  final String pageInput;
  final String zoomIn;
  final String zoomOut;
  final String loading;

  /// Headline when the file could not be opened or a page could not be
  /// rendered: the app's own words for a file that failed, never a sentence
  /// that reads like the feature is missing.
  final String failed;

  /// The reason line when there was nothing to draw at all (the renderer
  /// reported no pages, or produced no bitmap for a page).
  final String noData;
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
  bool _failed = false;

  /// What the platform said when it failed, shown under [PdfRenderLabels.failed]
  /// so a broken file reads as broken rather than as an absent feature.
  String? _reason;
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

  /// The reason a failure carries: the platform's own message when it sent
  /// one, because that is the only place a password-protected or truncated
  /// file is named.
  String? _reasonOf(Object e) {
    String? raw;
    if (e is PlatformException) {
      final m = (e.message ?? '').trim();
      raw = m.isNotEmpty ? m : e.code.trim();
    } else {
      raw = e.toString();
    }
    if (raw == null) return null;
    // Android hands back the throwable's own text, so a truncated file arrives
    // as "java.io.IOException: cannot open ...". The class name is noise in a
    // pane; what it says after the colon is the reason.
    raw = raw.replaceFirst(RegExp(r'^[\w.$]+(?:Exception|Error):\s*'), '').trim();
    if (raw.isEmpty) return null;
    return raw.length > 200 ? '${raw.substring(0, 200)}...' : raw;
  }

  void _fail(String? reason) {
    if (!mounted) return;
    setState(() {
      _failed = true;
      _reason = reason;
      _bytes = null;
    });
  }

  Future<void> _open() async {
    try {
      final count = await widget.renderer.open(widget.path);
      if (!mounted) return;
      if (count <= 0) {
        // A renderer that opens nothing has not succeeded: staying on the
        // loading line would be a spinner that never resolves.
        _fail(widget.labels.noData);
        return;
      }
      setState(() => _count = count);
      await _show(1);
    } catch (e) {
      _fail(_reasonOf(e));
    }
  }

  /// Shows [page], rendering it only when the cached bitmap is another page.
  Future<void> _show(int page) async {
    if (_count == 0) return;
    final target = page.clamp(1, _count);
    if (target != _renderedPage) {
      final Uint8List? bytes;
      try {
        bytes = await widget.renderer.render(target - 1, widget.renderWidth);
      } catch (e) {
        _fail(_reasonOf(e));
        return;
      }
      if (!mounted) return;
      if (bytes == null) {
        _fail(widget.labels.noData);
        return;
      }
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
    if (_failed) {
      // A file that will not parse says so, and says why. The headline is the
      // app's own words for a failed file; the line under it is what the
      // platform reported, because "unavailable" is what a missing feature
      // says and a corrupt PDF is not a missing feature.
      final th2 = Theme.of(context);
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                l.failed,
                key: const ValueKey('pdf-error'),
                textAlign: TextAlign.center,
              ),
              if (_reason != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(
                    _reason!,
                    key: const ValueKey('pdf-error-reason'),
                    textAlign: TextAlign.center,
                    style: th2.textTheme.bodySmall?.copyWith(
                      color: th2.colorScheme.onSurfaceVariant,
                    ),
                  ),
                ),
            ],
          ),
        ),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Material(
          color: th.colorScheme.surfaceContainer,
          // The control row stays left to right in both directions: the page
          // count and the page field are numbers, and an RTL row renders
          // " / 3" as "3 /". Because the row does not mirror, the chevrons
          // must not mirror either, which is why there is no RTL flip here:
          // a flipped chevron in an unmirrored row points the wrong way.
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                IconButton(
                  key: const ValueKey('pdf-prev'),
                  tooltip: l.previousPage,
                  onPressed: _page > 1 ? () => _show(_page - 1) : null,
                  icon: const Icon(Icons.chevron_left),
                ),
                SizedBox(
                  // 80, not 56: "Page number" is the catalog's own label and
                  // at 56 it floated above the field as "Page num...".
                  width: 80,
                  child: TextField(
                    key: const ValueKey('pdf-page-field'),
                    controller: _pageField,
                    textAlign: TextAlign.center,
                    keyboardType: TextInputType.number,
                    decoration: InputDecoration(
                      isDense: true,
                      labelText: l.pageInput,
                      border: InputBorder.none,
                    ),
                    onSubmitted: (v) {
                      final n = int.tryParse(v.trim());
                      if (n != null) _show(n);
                    },
                  ),
                ),
                // Nothing to count yet while the document is still opening:
                // "1 / 0" is a page count of a file we have not read.
                if (_count > 0)
                  Text(' / $_count', key: const ValueKey('pdf-page-count')),
                IconButton(
                  key: const ValueKey('pdf-next'),
                  tooltip: l.nextPage,
                  onPressed: _page < _count ? () => _show(_page + 1) : null,
                  icon: const Icon(Icons.chevron_right),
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
              : LayoutBuilder(
                  builder: (context, cons) {
                    // The bitmap is rendered at 1400px so it stays sharp when
                    // zoomed; drawing it at that size in a 360px pane would
                    // show a corner of the page. At zoom 1 it is fitted to the
                    // pane's width, and zooming widens it, which is what the
                    // horizontal scroll is for.
                    final width = cons.maxWidth * _zoom;
                    return SingleChildScrollView(
                      scrollDirection: Axis.vertical,
                      child: SingleChildScrollView(
                        scrollDirection: Axis.horizontal,
                        child: SizedBox(
                          width: width,
                          child: Image.memory(
                            _bytes!,
                            key: const ValueKey('pdf-page-image'),
                            fit: BoxFit.fitWidth,
                            gaplessPlayback: true,
                          ),
                        ),
                      ),
                    );
                  },
                ),
        ),
      ],
    );
  }
}
