import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' show SemanticsFlag;

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_doc_preview/reev_doc_preview.dart';

Uint8List fx(String n) => File('test/fixtures/$n').readAsBytesSync();

void main() {
  for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
    for (final scale in [1.0, 2.0]) {
      testWidgets('a11y A1-A3 doc preview $dir x$scale', (t) async {
        final h = t.ensureSemantics();
        await t.pumpWidget(MaterialApp(
          builder: (c, child) => MediaQuery(
            data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
            child: Directionality(textDirection: dir, child: child!),
          ),
          home: Scaffold(
            body: DocumentPreviewPane(
              path: 'a.xlsx',
              host: DocPreviewHost(readFile: (p) async => fx('sample.xlsx')),
            ),
          ),
        ));
        await t.pumpAndSettle(const Duration(milliseconds: 100));
        expect(find.byType(SheetGridView), findsOneWidget);
        await expectLater(t, meetsGuideline(androidTapTargetGuideline));
        await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
        await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
        h.dispose();
      });
    }
  }

  testWidgets('error state is a live region', (t) async {
    final h = t.ensureSemantics();
    await t.pumpWidget(MaterialApp(
      home: Scaffold(
        body: DocumentPreviewPane(
          path: 'a.xlsx',
          host: DocPreviewHost(readFile: (p) async => throw StateError('x')),
        ),
      ),
    ));
    await t.pumpAndSettle(const Duration(milliseconds: 100));
    final live = t.semantics.simulatedAccessibilityTraversal().any((n) => n.hasFlag(SemanticsFlag.isLiveRegion));
    expect(live, isTrue);
    h.dispose();
  });
}
