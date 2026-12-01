import 'dart:typed_data';

enum DocPreviewKind { pdf, docx, xlsx, pptx }

/// Map a file name to a previewable kind (null = not previewable here).
DocPreviewKind? docPreviewKindForPath(String path) {
  final p = path.trim().toLowerCase();
  if (p.endsWith('.pdf')) return DocPreviewKind.pdf;
  if (p.endsWith('.docx')) return DocPreviewKind.docx;
  if (p.endsWith('.pptx')) return DocPreviewKind.pptx;
  if (p.endsWith('.xlsx') || p.endsWith('.xlsm')) return DocPreviewKind.xlsx;
  return null;
}

class DocTooLargeException implements Exception {
  DocTooLargeException(this.bytes, this.limit);
  final int bytes, limit;
  @override
  String toString() => 'DocTooLargeException($bytes > $limit)';
}

/// Host services. The host does the authenticated read (workspace file /
/// artifact) and hands back bytes: the server token never reaches the views.
class DocPreviewHost {
  const DocPreviewHost({required this.readFile, this.onOpenUrl, this.maxBytes = 25 * 1024 * 1024, this.fileSize});

  /// Read the whole file. Throw on failure.
  final Future<Uint8List> Function(String path) readFile;

  /// Optional cheap size probe so oversized files are refused before reading.
  final Future<int> Function(String path)? fileSize;

  /// Receives only sanitized http(s) URLs from document links.
  final void Function(String url)? onOpenUrl;
  final int maxBytes;

  Future<Uint8List> load(String path) async {
    if (fileSize != null) {
      final n = await fileSize!(path);
      if (n > maxBytes) throw DocTooLargeException(n, maxBytes);
    }
    final b = await readFile(path);
    if (b.length > maxBytes) throw DocTooLargeException(b.length, maxBytes);
    return b;
  }
}

class DocPreviewLabels {
  const DocPreviewLabels({
    this.loading = 'Loading preview...',
    this.loadError = 'Preview unavailable for this file.',
    this.tooLarge = 'File is too large to preview.',
    this.noData = 'No data',
    this.zoomIn = 'Zoom in',
    this.zoomOut = 'Zoom out',
    this.previousPage = 'Previous page',
    this.nextPage = 'Next page',
    this.page = 'Page',
    this.of = 'of',
    this.truncatedRows = 'Showing the first rows only.',
    this.truncatedCols = 'Showing the first columns only.',
    this.emptySheet = 'Empty sheet',
    this.sheets = 'Sheets',
  });
  const DocPreviewLabels.ar()
      : loading = 'جارٍ تحميل المعاينة...',
        loadError = 'المعاينة غير متاحة لهذا الملف.',
        tooLarge = 'الملف كبير جدًا للمعاينة.',
        noData = 'لا توجد بيانات',
        zoomIn = 'تكبير',
        zoomOut = 'تصغير',
        previousPage = 'الصفحة السابقة',
        nextPage = 'الصفحة التالية',
        page = 'صفحة',
        of = 'من',
        truncatedRows = 'يتم عرض الصفوف الأولى فقط.',
        truncatedCols = 'يتم عرض الأعمدة الأولى فقط.',
        emptySheet = 'ورقة فارغة',
        sheets = 'الأوراق';
  final String loading, loadError, tooLarge, noData, zoomIn, zoomOut, previousPage, nextPage, page, of;
  final String truncatedRows, truncatedCols, emptySheet, sheets;
}
