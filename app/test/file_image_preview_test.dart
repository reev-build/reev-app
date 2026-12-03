import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/file_image_preview.dart';
import 'package:reev_design/reev_design.dart';

final _png = base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==');

Widget _host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(body: SizedBox(width: 360, height: 640, child: child)),
    );

void main() {
  testWidgets('png bytes render as an image', (t) async {
    await t.pumpWidget(_host(FileImagePreview(bytes: _png, unavailableText: 'N/A')));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('file-image-preview')), findsOneWidget);
    expect(find.text('N/A'), findsNothing);
  });

  testWidgets('undecodable bytes show the unavailable state', (t) async {
    await t.pumpWidget(_host(FileImagePreview(
        bytes: Uint8List.fromList([1, 2, 3, 4]), unavailableText: 'N/A')));
    await t.pumpAndSettle();
    expect(find.text('N/A'), findsOneWidget);
  });

  test('loader: ok returns bytes; a failed, empty or missing loader throws', () async {
    expect(await loadImageBytes((_) async => _png, '/a.png'), _png);
    await expectLater(loadImageBytes((_) async => throw 'denied', '/a.png'), throwsA('denied'));
    await expectLater(loadImageBytes((_) async => Uint8List(0), '/a.png'), throwsA(isA<FormatException>()));
    await expectLater(loadImageBytes(null, '/a.png'), throwsA(isA<StateError>()));
  });

  test('chunked read stitches ranges until an empty chunk', () async {
    final data = Uint8List.fromList(List.generate(2500000, (i) => i % 251));
    final calls = <List<int>>[];
    final got = await readImageInChunks((off, len) async {
      calls.add([off, len]);
      final end = (off + len).clamp(0, data.length);
      final c = off >= data.length ? Uint8List(0) : data.sublist(off, end);
      return {'path': '/a.png', 'dataBase64': base64Encode(c), 'bytesRead': c.length};
    });
    expect(got, data);
    expect(calls.map((c) => c[0]), [0, 1048576, 2097152, 2500000]);
    await expectLater(readImageInChunks((_, _) async => {'x': 1}), throwsA(isA<FormatException>()));
  });
}
