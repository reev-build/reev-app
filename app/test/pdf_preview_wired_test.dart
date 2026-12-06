import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/doc_preview_host.dart';
import 'package:reev_app/shell/pdf_render_preview.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_doc_preview/reev_doc_preview.dart';

final Uint8List _png = Uint8List.fromList(const [
  0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, //
  0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
  0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
  0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xFC, 0xCF, 0xC0, 0x50,
  0x0F, 0x00, 0x04, 0x85, 0x01, 0x80, 0x84, 0xA9, 0x8C, 0x21, 0x00, 0x00,
  0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
]);

const _labels = PdfRenderLabels(
  previousPage: 'Previous page',
  nextPage: 'Next page',
  pageInput: 'Page',
  zoomIn: 'Zoom in',
  zoomOut: 'Zoom out',
  loading: 'Loading PDF...',
  failed: 'Failed to load PDF',
  noData: 'No PDF data',
);

class _FakeRender implements PdfRenderChannel {
  final List<String> opens = [];
  @override
  Future<int> open(String path) async {
    opens.add(path);
    return 2;
  }

  @override
  Future<Uint8List?> render(int index, int widthPx) async => _png;
  @override
  Future<void> close() async {}
}

void main() {
  // The pane used to answer a PDF with "PDF preview is not available yet."
  // Nothing may put that branch back without deleting this test.
  test('the side pane carries no pdf-unavailable branch', () {
    final src = File('lib/shell/side_pane_tabs.dart').readAsStringSync();
    expect(src.contains('PDF preview is not available yet'), isFalse);
    expect(src.contains('pdf-unavailable'), isFalse);
    expect(src.contains('PdfRenderPreview('), isTrue);
  });

  testWidgets(
    'a .pdf path is handed to the pdf builder, which opens it for rendering',
    (t) async {
      final bytes = Uint8List.fromList(List<int>.filled(2048, 0x25));
      Future<Object?> rpc(String m, Map<String, dynamic> p) async {
        if (m == 'host/file/stat') {
          return {'path': p['path'], 'type': 'file', 'size': bytes.length};
        }
        if (m == 'host/file/readFileRange') {
          final off = p['offset'] as int;
          final len = p['length'] as int;
          final c = off >= bytes.length
              ? <int>[]
              : bytes.sublist(off, (off + len).clamp(0, bytes.length));
          return {'dataBase64': base64Encode(c), 'bytesRead': c.length};
        }
        throw 'unexpected $m';
      }

      final r = _FakeRender();
      var built = 0;
      await t.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: Scaffold(
            body: SizedBox(
              width: 420,
              height: 640,
              child: DocumentPreviewPane(
                path: '/w/paper.pdf',
                host: docPreviewHostFor(rpc),
                pdfBuilder: (_) {
                  built++;
                  return PdfRenderPreview(
                    path: '/w/paper.pdf',
                    labels: _labels,
                    renderer: r,
                  );
                },
              ),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(built, 1);
      expect(r.opens, ['/w/paper.pdf']);
      expect(find.byType(PdfRenderPreview), findsOneWidget);
      expect(find.byKey(const ValueKey('doc-error')), findsNothing);
    },
  );
}
