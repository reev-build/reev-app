import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:reev_doc_preview/reev_doc_preview.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'file_image_preview.dart';

typedef HostCall = Future<Object?> Function(String method, Map<String, dynamic> params);

/// Host for the docx/pptx/xlsx preview: bytes come from the hub's chunked
/// host/file/readFileRange, size from host/file/stat (refused before reading
/// when over the package cap, 25 MB).
DocPreviewHost docPreviewHostFor(HostCall rpc, {void Function(String url)? onOpenUrl}) {
  const cap = 25 * 1024 * 1024;
  return DocPreviewHost(
    maxBytes: cap,
    onOpenUrl: onOpenUrl,
    fileSize: (path) async {
      final res = await rpc('host/file/stat', {'path': path});
      final n = res is Map ? res['size'] : null;
      if (n is! num) throw const FormatException('stat: no size');
      return n.toInt();
    },
    readFile: (path) async {
      final Uint8List b = await readImageInChunks(
          (offset, length) => rpc('host/file/readFileRange',
              {'path': path, 'offset': offset, 'length': length}),
          maxBytes: cap);
      return b;
    },
  );
}

/// Labels for the doc previews: the package's own en/ar tables (the Arabic set
/// ships with the package, pending glossary review) with the too-large line
/// taken from the catalog key codeViewerOfficeTooLarge.
DocPreviewLabels docLabelsOf(BuildContext context, ReevL10n r) {
  final ar = Localizations.localeOf(context).languageCode == 'ar';
  final b = ar ? const DocPreviewLabels.ar() : const DocPreviewLabels();
  return DocPreviewLabels(
    loading: b.loading,
    loadError: b.loadError,
    tooLarge: r.codeViewerOfficeTooLarge,
    noData: b.noData,
    zoomIn: b.zoomIn,
    zoomOut: b.zoomOut,
    previousPage: b.previousPage,
    nextPage: b.nextPage,
    page: b.page,
    of: b.of,
    truncatedRows: b.truncatedRows,
    truncatedCols: b.truncatedCols,
    emptySheet: b.emptySheet,
    sheets: b.sheets,
  );
}
