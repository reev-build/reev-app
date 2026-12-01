/// PDF previewer on pdfrx (PDFium). Separate package so the native-assets
/// build (needs a C toolchain) and the Flutter-3.50 pin stay out of the core
/// preview package. Wire as DocumentPreviewPane(pdfBuilder: pdfPreviewBuilder(host, path)).
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:pdfrx/pdfrx.dart';

import 'package:reev_doc_preview/reev_doc_preview.dart';

/// PDF preview on pdfrx (PDFium). Bytes come from the host; password-protected
/// files show the error banner. Document links go through sanitizeDocumentHref
/// and only http(s) reaches the host's onOpenUrl; in-document destinations are
/// followed by the viewer.
class PdfPreview extends StatefulWidget {
  const PdfPreview({super.key, required this.bytes, required this.sourceName, this.onOpenUrl, this.labels = const DocPreviewLabels()});
  final Uint8List bytes;
  final String sourceName;
  final void Function(String url)? onOpenUrl;
  final DocPreviewLabels labels;
  @override
  State<PdfPreview> createState() => _PdfPreviewState();
}

class _PdfPreviewState extends State<PdfPreview> {
  final _c = PdfViewerController();
  int _page = 1, _count = 0;

  void _tap(PdfLink l) {
    final u = l.url;
    if (u != null) {
      final safe = sanitizeDocumentHref(u.toString());
      if (safe != null && !safe.startsWith('#')) widget.onOpenUrl?.call(safe);
      return;
    }
    if (l.dest != null && _c.isReady) _c.goToDest(l.dest);
  }

  void _go(int p) {
    if (!_c.isReady || _count == 0) return;
    _c.goToPage(pageNumber: p.clamp(1, _count));
  }

  @override
  Widget build(BuildContext context) {
    final th = Theme.of(context);
    final L = widget.labels;
    return Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
      Material(
        color: th.colorScheme.surfaceContainer,
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
            IconButton(key: const ValueKey('pdf-prev'), tooltip: L.previousPage, onPressed: _page > 1 ? () => _go(_page - 1) : null, icon: Icon(Directionality.of(context) == TextDirection.rtl ? Icons.chevron_right : Icons.chevron_left)),
            Text(_count == 0 ? '' : '${L.page} $_page ${L.of} $_count', key: const ValueKey('pdf-pageno')),
            IconButton(key: const ValueKey('pdf-next'), tooltip: L.nextPage, onPressed: _page < _count ? () => _go(_page + 1) : null, icon: Icon(Directionality.of(context) == TextDirection.rtl ? Icons.chevron_left : Icons.chevron_right)),
            const SizedBox(width: 12),
            IconButton(tooltip: L.zoomOut, onPressed: _c.isReady ? () => _c.zoomDown() : null, icon: const Icon(Icons.zoom_out)),
            IconButton(tooltip: L.zoomIn, onPressed: _c.isReady ? () => _c.zoomUp() : null, icon: const Icon(Icons.zoom_in)),
          ]),
        ),
      ),
      Expanded(
        child: PdfViewer.data(
          widget.bytes,
          sourceName: widget.sourceName,
          controller: _c,
          params: PdfViewerParams(
            backgroundColor: th.colorScheme.surfaceContainerHighest,
            onViewerReady: (doc, c) {
              if (mounted) setState(() => _count = doc.pages.length);
            },
            onPageChanged: (p) {
              if (mounted && p != null) setState(() => _page = p);
            },
            linkHandlerParams: PdfLinkHandlerParams(onLinkTap: _tap),
            loadingBannerBuilder: (c, d, t) => Center(child: Text(L.loading)),
            errorBannerBuilder: (c, e, s, r) => Center(child: Padding(padding: const EdgeInsets.all(16), child: Text(L.loadError))),
          ),
        ),
      ),
    ]);
  }
}

Widget Function(Uint8List bytes) pdfPreviewBuilder(DocPreviewHost host, String path, {DocPreviewLabels labels = const DocPreviewLabels()}) =>
    (bytes) => PdfPreview(bytes: bytes, sourceName: path, onOpenUrl: host.onOpenUrl, labels: labels);
