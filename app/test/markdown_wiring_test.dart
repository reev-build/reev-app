import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/markdown_context.dart';

void main() {
  test('writeCsv writes a UTF-8 BOM and de-duplicates names', () async {
    final d = await Directory.systemTemp.createTemp('csv');
    addTearDown(() => d.delete(recursive: true));
    final f1 = await writeCsv(d, 'table.csv', '\uFEFFa,b\n1,٢');
    final f2 = await writeCsv(d, 'table.csv', 'x');
    final bytes = await f1.readAsBytes();
    expect(bytes.take(3), [0xEF, 0xBB, 0xBF]);
    expect(f2.path.endsWith('table (1).csv'), isTrue);
    expect((await f2.readAsBytes()).take(3), [0xEF, 0xBB, 0xBF]);
  });

  test('context: Arabic labels, saver gates the download button, stable', () {
    Future<bool> saver(String n, String c) async => true;
    final ar = markdownContextFor('ar', saver);
    final en = markdownContextFor('en', null);
    expect(ar.labels.tableDownload, 'تنزيل CSV');
    expect(en.labels.tableDownload, 'Download CSV');
    expect(ar.onSaveTable, isNotNull);
    expect(en.onSaveTable, isNull);
    expect(ar.onNotify, isNotNull);
    expect(identical(ar, markdownContextFor('ar', saver)), isTrue);
  });
}
