import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import 'host.dart';
import 'office_webview.dart';
import 'sheet_view.dart';
import 'xlsx.dart';

/// Dispatches a path to the right previewer. The host reads the bytes
/// (DocPreviewHost.load enforces the size cap); views never see tokens.
class DocumentPreviewPane extends StatefulWidget {
  const DocumentPreviewPane({
    super.key,
    required this.path,
    required this.host,
    this.kind,
    this.dark = false,
    this.labels = const DocPreviewLabels(),
    this.xlsxLimits = const XlsxLimits(),
    this.officeBuilder,
    this.pdfBuilder,
  });
  final String path;
  final DocPreviewKind? kind;
  final DocPreviewHost host;
  final bool dark;
  final DocPreviewLabels labels;
  final XlsxLimits xlsxLimits;

  /// Platform views are injected: pdfBuilder from reev_pdf_preview (pdfrx),
  /// officeBuilder optional (default WebView viewer).
  final Widget Function(DocPreviewKind kind, Uint8List bytes)? officeBuilder;
  final Widget Function(Uint8List bytes)? pdfBuilder;
  @override
  State<DocumentPreviewPane> createState() => _DocumentPreviewPaneState();
}

class _Loaded {
  _Loaded(this.kind, this.bytes, [this.workbook]);
  final DocPreviewKind kind;
  final Uint8List bytes;
  final XlsxWorkbook? workbook;
}

class _DocumentPreviewPaneState extends State<DocumentPreviewPane> {
  late Future<_Loaded> _f;

  @override
  void initState() {
    super.initState();
    _f = _load();
  }

  @override
  void didUpdateWidget(DocumentPreviewPane old) {
    super.didUpdateWidget(old);
    if (old.path != widget.path || old.kind != widget.kind) _f = _load();
  }

  Future<_Loaded> _load() async {
    final kind = widget.kind ?? docPreviewKindForPath(widget.path);
    if (kind == null) throw UnsupportedError('no preview for ${widget.path}');
    final bytes = await widget.host.load(widget.path);
    if (kind == DocPreviewKind.xlsx) return _Loaded(kind, bytes, parseXlsx(bytes, limits: widget.xlsxLimits));
    return _Loaded(kind, bytes);
  }

  @override
  Widget build(BuildContext context) {
    final L = widget.labels;
    return FutureBuilder<_Loaded>(
      future: _f,
      builder: (c, snap) {
        if (snap.hasError) {
          final e = snap.error;
          return Center(
              child: Padding(
            padding: const EdgeInsets.all(16),
            child: Semantics(
                liveRegion: true,
                child: Text(e is DocTooLargeException ? L.tooLarge : L.loadError, key: const ValueKey('doc-error'))),
          ));
        }
        if (!snap.hasData) return Center(child: Semantics(liveRegion: true, child: Text(L.loading)));
        final d = snap.data!;
        switch (d.kind) {
          case DocPreviewKind.pdf:
            final b = widget.pdfBuilder;
            return b == null ? Center(child: Text(L.loadError)) : b(d.bytes);
          case DocPreviewKind.xlsx:
            return SheetGridView(workbook: d.workbook!, labels: L);
          case DocPreviewKind.docx:
          case DocPreviewKind.pptx:
            return widget.officeBuilder?.call(d.kind, d.bytes) ??
                OfficeWebPreview(kind: d.kind, bytes: d.bytes, dark: widget.dark, onOpenUrl: widget.host.onOpenUrl, labels: L);
        }
      },
    );
  }
}
