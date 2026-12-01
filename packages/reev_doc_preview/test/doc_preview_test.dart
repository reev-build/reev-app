import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:archive/archive.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_doc_preview/reev_doc_preview.dart';

Uint8List fx(String n) => File('test/fixtures/$n').readAsBytesSync();

Widget app(Widget w) => MaterialApp(home: Scaffold(body: w));

void main() {
  group('link safety (ported from officeFilePreview.test.ts)', () {
    test('only http(s) and in-document anchors', () {
      expect(sanitizeDocumentHref('https://example.com/a'), 'https://example.com/a');
      expect(sanitizeDocumentHref('HTTP://example.com/a'), 'HTTP://example.com/a');
      expect(sanitizeDocumentHref('#section-1'), '#section-1');
      expect(sanitizeDocumentHref('#'), isNull);
      expect(sanitizeDocumentHref('javascript:alert(1)'), isNull);
      expect(sanitizeDocumentHref('java\nscript:alert(1)'), isNull);
      expect(sanitizeDocumentHref('j%61vascript:alert(1)'), isNull);
      expect(sanitizeDocumentHref('data:text/html,<script>alert(1)</script>'), isNull);
      expect(sanitizeDocumentHref('file:///tmp/secret'), isNull);
      expect(sanitizeDocumentHref('//evil.example/redirect'), isNull);
      expect(sanitizeDocumentHref(null), isNull);
    });
  });

  group('kind mapping', () {
    test('extensions', () {
      expect(docPreviewKindForPath('a/B.PDF'), DocPreviewKind.pdf);
      expect(docPreviewKindForPath('x.docx'), DocPreviewKind.docx);
      expect(docPreviewKindForPath('x.pptx'), DocPreviewKind.pptx);
      expect(docPreviewKindForPath('x.xlsx'), DocPreviewKind.xlsx);
      expect(docPreviewKindForPath('x.doc'), isNull);
      expect(docPreviewKindForPath('x.md'), isNull);
    });
  });

  group('web transport', () {
    test('chunks reassemble to the original bytes and stay <= 256 KiB', () {
      final data = Uint8List.fromList(List.generate(500 * 1024 + 7, (i) => i * 31 % 256));
      final chunks = chunkBase64(data).toList();
      expect(chunks.length, 3);
      expect(chunks.every((c) => c.length <= 256 * 1024), isTrue);
      final back = BytesBuilder();
      for (final c in chunks) {
        back.add(base64Decode(c));
      }
      expect(back.toBytes(), data);
      expect(chunkBase64(Uint8List(0)).toList(), isEmpty);
    });
    test('page messages parsed; unsafe links dropped', () {
      expect(parseDocMessage('{"type":"ready"}'), isA<DocWebReady>());
      expect(parseDocMessage('{"type":"rendered"}'), isA<DocWebRendered>());
      expect((parseDocMessage('{"type":"error","error":"boom"}') as DocWebError).message, 'boom');
      expect((parseDocMessage('{"type":"openUrl","url":"https://a.b/c"}') as DocWebOpenUrl).url, 'https://a.b/c');
      expect(parseDocMessage('{"type":"openUrl","url":"javascript:1"}'), isNull);
      expect(parseDocMessage('{"type":"openUrl","url":"#x"}'), isNull);
      expect(parseDocMessage('{"type":"nope"}'), isNull);
      expect(parseDocMessage('not json'), isNull);
    });
  });

  group('host', () {
    test('size probe refuses before reading; post-read cap too', () async {
      var reads = 0;
      final h = DocPreviewHost(readFile: (p) async { reads++; return Uint8List(10); }, fileSize: (p) async => 1000, maxBytes: 100);
      await expectLater(h.load('a.pdf'), throwsA(isA<DocTooLargeException>()));
      expect(reads, 0);
      final h2 = DocPreviewHost(readFile: (p) async => Uint8List(101), maxBytes: 100);
      await expectLater(h2.load('a.pdf'), throwsA(isA<DocTooLargeException>()));
      expect(await DocPreviewHost(readFile: (p) async => Uint8List(5), maxBytes: 100).load('a'), hasLength(5));
    });
  });

  group('xlsx reader', () {
    test('sheets, strings, numbers, dates, bools, percent, formulas, hidden skipped', () {
      final wb = parseXlsx(fx('sample.xlsx'));
      expect(wb.sheets.map((s) => s.name), ['Sales', 'Notes']);
      final s = wb.sheets[0];
      expect(s.rows[0], ['Name', 'Qty', 'Price', 'Date', 'Ok', 'Pct']);
      expect(s.rows[1].sublist(0, 6), ['Widget', '3', '2.5', '2026-03-04', 'TRUE', '25%']);
      expect(s.rows[2].sublist(0, 6), ['مُنتَج', '10', '0.1', '2026-03-05 14:30', 'FALSE', '50%']);
      // formula cell: openpyxl writes no cached value, so it stays empty (values only)
      expect(s.rows[1].length, 6);
      final n = wb.sheets[1];
      expect(n.rows[0][0], 'top');
      expect(n.rows[2][1], 'hello');
      expect(n.rows[1], ['', '']);
    });
    test('row/col caps flag truncation', () {
      final wb = parseXlsx(fx('sample.xlsx'), limits: const XlsxLimits(maxRows: 2, maxCols: 3));
      final s = wb.sheets[0];
      expect(s.rows.length, 2);
      expect(s.colCount, 3);
      expect(s.truncatedRows, isTrue);
      expect(s.truncatedCols, isTrue);
    });
    test('zip bomb / oversize part refused; garbage refused', () {
      expect(() => parseXlsx(fx('sample.xlsx'), limits: const XlsxLimits(maxPartBytes: 100)), throwsA(isA<XlsxFormatException>()));
      expect(() => parseXlsx(Uint8List.fromList([1, 2, 3, 4])), throwsA(isA<XlsxFormatException>()));
      final z = Archive()..addFile(ArchiveFile('x.txt', 3, [1, 2, 3]));
      expect(() => parseXlsx(Uint8List.fromList(ZipEncoder().encode(z))), throwsA(isA<XlsxFormatException>()));
    });
    test('column labels', () {
      expect([0, 1, 25, 26, 27, 701, 702].map(columnLabel), ['A', 'B', 'Z', 'AA', 'AB', 'ZZ', 'AAA']);
    });
  });

  group('widgets', () {
    testWidgets('sheet grid: tabs switch, letters/row numbers, rtl cell, no hidden sheet', (t) async {
      final wb = parseXlsx(fx('sample.xlsx'));
      await t.pumpWidget(app(SheetGridView(workbook: wb)));
      expect(find.text('Widget'), findsOneWidget);
      expect(find.text('A'), findsOneWidget);
      expect(find.text('2026-03-04'), findsOneWidget);
      expect(find.byKey(const ValueKey('sheet-tab-1')), findsOneWidget);
      expect(find.byKey(const ValueKey('sheet-tab-2')), findsNothing);
      expect(find.text('secret'), findsNothing);
      final ar = t.widget<Text>(find.text('مُنتَج'));
      expect(ar.textDirection, TextDirection.rtl);
      await t.tap(find.byKey(const ValueKey('sheet-tab-1')));
      await t.pump();
      expect(find.text('hello'), findsOneWidget);
      expect(find.text('Widget'), findsNothing);
    });
    testWidgets('pane: xlsx native, docx/pptx/pdf routed to builders, errors localized', (t) async {
      final host = DocPreviewHost(readFile: (p) async => p.endsWith('xlsx') ? fx('sample.xlsx') : Uint8List.fromList([1, 2, 3]));
      await t.pumpWidget(app(DocumentPreviewPane(path: 'a.xlsx', host: host)));
      await t.pumpAndSettle();
      expect(find.text('Widget'), findsOneWidget);

      for (final e in {'a.docx': 'docx', 'a.pptx': 'pptx'}.entries) {
        await t.pumpWidget(app(DocumentPreviewPane(
            key: ValueKey(e.key), path: e.key, host: host, officeBuilder: (k, b) => Text('office ${k.name} ${b.length}'))));
        await t.pumpAndSettle();
        expect(find.text('office ${e.value} 3'), findsOneWidget);
      }
      await t.pumpWidget(app(DocumentPreviewPane(path: 'a.pdf', host: host, pdfBuilder: (b) => Text('pdf ${b.length}'))));
      await t.pumpAndSettle();
      expect(find.text('pdf 3'), findsOneWidget);

      await t.pumpWidget(app(DocumentPreviewPane(key: const ValueKey('x'), path: 'a.txt', host: host)));
      await t.pumpAndSettle();
      expect(find.text(const DocPreviewLabels().loadError), findsOneWidget);

      final big = DocPreviewHost(readFile: (p) async => Uint8List(50), maxBytes: 10);
      await t.pumpWidget(app(DocumentPreviewPane(key: const ValueKey('b'), path: 'a.pdf', host: big, labels: const DocPreviewLabels.ar())));
      await t.pumpAndSettle();
      expect(find.text(const DocPreviewLabels.ar().tooLarge), findsOneWidget);

      await t.pumpWidget(app(DocumentPreviewPane(key: const ValueKey('c'), path: 'a.xlsx', host: DocPreviewHost(readFile: (p) async => Uint8List.fromList([9, 9, 9, 9])))));
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('doc-error')), findsOneWidget);
    });
  });
}
