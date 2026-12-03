import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

Widget _host(Widget c) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(body: SizedBox(width: 360, height: 640, child: c)),
    );

void main() {
  test('office files are document sources; pdf and legacy stay plain files', () {
    expect(viewerSourceForFile('/w/a.docx').kind, ViewerKind.document);
    expect(viewerSourceForFile('/w/a.XLSX').kind, ViewerKind.document);
    expect(viewerSourceForFile('/w/a.pptx').kind, ViewerKind.document);
    expect(viewerSourceForFile('/w/a.pdf').kind, ViewerKind.file);
    expect(viewerSourceForFile('/w/a.doc').kind, ViewerKind.file);
  });

  testWidgets('binary state offers Open in another app and fires the callback', (t) async {
    var opened = 0;
    await t.pumpWidget(_host(CodeViewerEntry(
      source: viewerSourceForFile('/w/a.pdf'),
      content: const ViewerContent.binary(),
      strings: ExplorerStrings.en,
      onOpenExternal: () => opened++,
    )));
    expect(find.byKey(const ValueKey('viewer-open-external')), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('viewer-open-external-body')));
    expect(opened, 1);
    expect(find.text('Open in another app'), findsWidgets);
  });

  testWidgets('document body comes from documentBuilder; no action without callback', (t) async {
    await t.pumpWidget(_host(CodeViewerEntry(
      source: viewerSourceForFile('/w/a.docx'),
      content: const ViewerContent.ready(''),
      strings: ExplorerStrings.ar,
      documentBuilder: (_) => const Text('DOC-BODY'),
    )));
    expect(find.text('DOC-BODY'), findsOneWidget);
    expect(find.byKey(const ValueKey('viewer-open-external')), findsNothing);
  });
}
