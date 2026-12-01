import 'dart:io';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_pdf_preview/reev_pdf_preview.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger.setMockMethodCallHandler(
      const MethodChannel('plugins.flutter.io/path_provider'), (call) async => Directory.systemTemp.path);
  testWidgets('pdf preview shows toolbar and page count', (t) async {
    await t.pumpWidget(MaterialApp(home: Scaffold(body: PdfPreview(bytes: File('test/sample.pdf').readAsBytesSync(), sourceName: 'sample.pdf'))));
    for (var i = 0; i < 40 && find.text('Page 1 of 2').evaluate().isEmpty; i++) {
      await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
      await t.pump();
    }
    expect(find.byKey(const ValueKey('pdf-prev')), findsOneWidget);
    expect(find.text('Page 1 of 2'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    await t.pump(const Duration(seconds: 1));
  });
}
