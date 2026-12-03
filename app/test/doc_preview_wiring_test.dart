import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/doc_preview_host.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_doc_preview/reev_doc_preview.dart';

void main() {
  final bytes = File('../packages/reev_doc_preview/test/fixtures/sample.xlsx').readAsBytesSync();

  Future<Object?> rpc(String m, Map<String, dynamic> p) async {
    if (m == 'host/file/stat') return {'path': p['path'], 'type': 'file', 'size': bytes.length};
    if (m == 'host/file/readFileRange') {
      final off = p['offset'] as int;
      final len = p['length'] as int;
      final c = off >= bytes.length ? <int>[] : bytes.sublist(off, (off + len).clamp(0, bytes.length));
      return {'dataBase64': base64Encode(c), 'bytesRead': c.length};
    }
    throw 'unexpected $m';
  }

  testWidgets('xlsx opens through the host RPC chunks into the sheet grid', (t) async {
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
          body: SizedBox(
              width: 360,
              height: 640,
              child: DocumentPreviewPane(path: '/w/sample.xlsx', host: docPreviewHostFor(rpc)))),
    ));
    await t.pumpAndSettle();
    expect(find.byType(SheetGridView), findsOneWidget);
    expect(find.byKey(const ValueKey('doc-error')), findsNothing);
  });

  testWidgets('a failing read shows the preview error, not a crash', (t) async {
    Future<Object?> bad(String m, Map<String, dynamic> p) async => throw 'denied';
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
          body: DocumentPreviewPane(path: '/w/sample.xlsx', host: docPreviewHostFor(bad))),
    ));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('doc-error')), findsOneWidget);
  });

  testWidgets('a file over the cap is refused from stat before any read', (t) async {
    var reads = 0;
    Future<Object?> big(String m, Map<String, dynamic> p) async {
      if (m == 'host/file/stat') return {'size': 26 * 1024 * 1024};
      reads++;
      return {};
    }
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
          body: DocumentPreviewPane(path: '/w/big.xlsx', host: docPreviewHostFor(big))),
    ));
    await t.pumpAndSettle();
    expect(reads, 0);
    expect(find.byKey(const ValueKey('doc-error')), findsOneWidget);
  });
}
