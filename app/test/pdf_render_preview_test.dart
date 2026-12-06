import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/pdf_render_preview.dart';

/// A 1x1 PNG, so Image.memory has real bytes to decode.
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
  loading: 'Loading preview...',
  loadError: 'Preview unavailable for this file.',
);

/// Stands in for the `reev/pdf` channel: records what the widget asked for.
class _FakeRender implements PdfRenderChannel {
  _FakeRender({this.count = 3, this.failOpen = false});

  final int count;
  final bool failOpen;
  final List<String> opens = [];
  final List<List<int>> renders = [];
  int closes = 0;

  @override
  Future<int> open(String path) async {
    opens.add(path);
    if (failOpen) {
      throw PlatformException(code: 'pdf_error', message: 'not a document');
    }
    return count;
  }

  @override
  Future<Uint8List?> render(int index, int widthPx) async {
    renders.add([index, widthPx]);
    return _png;
  }

  @override
  Future<void> close() async => closes++;
}

/// Holds `open` open so the loading state can be observed.
class _SlowRender extends _FakeRender {
  final gate = Completer<int>();
  @override
  Future<int> open(String path) {
    opens.add(path);
    return gate.future;
  }
}

Future<void> _mount(WidgetTester t, PdfRenderChannel renderer) async {
  await t.pumpWidget(
    MaterialApp(
      home: Scaffold(
        body: SizedBox(
          width: 420,
          height: 640,
          child: PdfRenderPreview(
            path: '/w/paper.pdf',
            labels: _labels,
            renderer: renderer,
          ),
        ),
      ),
    ),
  );
  await t.pump();
  await t.pump();
}

void main() {
  testWidgets(
    'opens the document once and renders the first page at the render width',
    (t) async {
      final r = _FakeRender();
      await _mount(t, r);
      expect(r.opens, ['/w/paper.pdf']);
      expect(r.renders, [
        [0, 1400],
      ]);
      expect(find.byKey(const ValueKey('pdf-page-image')), findsOneWidget);
      expect(find.byKey(const ValueKey('pdf-page-count')), findsOneWidget);
    },
  );

  testWidgets('next and previous ask the renderer for that page', (t) async {
    final r = _FakeRender();
    await _mount(t, r);
    await t.tap(find.byKey(const ValueKey('pdf-next')));
    await t.pump();
    expect(r.renders.last, [1, 1400]);
    expect(
      (t
              .widget<TextField>(find.byKey(const ValueKey('pdf-page-field')))
              .controller)!
          .text,
      '2',
    );
    await t.tap(find.byKey(const ValueKey('pdf-prev')));
    await t.pump();
    expect(r.renders.last, [0, 1400]);
    // The first page has nothing before it and the last nothing after it.
    expect(
      t.widget<IconButton>(find.byKey(const ValueKey('pdf-prev'))).onPressed,
      isNull,
    );
  });

  testWidgets('the page field jumps to a page and clamps to the document', (
    t,
  ) async {
    final r = _FakeRender(count: 4);
    await _mount(t, r);
    await t.enterText(find.byKey(const ValueKey('pdf-page-field')), '3');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pump();
    expect(r.renders.last, [2, 1400]);
    expect(
      t
          .widget<TextField>(find.byKey(const ValueKey('pdf-page-field')))
          .controller!
          .text,
      '3',
    );
    // Past the end lands on the last page, and before the start on the first.
    await t.enterText(find.byKey(const ValueKey('pdf-page-field')), '99');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pump();
    expect(r.renders.last, [3, 1400]);
    expect(
      t
          .widget<TextField>(find.byKey(const ValueKey('pdf-page-field')))
          .controller!
          .text,
      '4',
    );
    await t.enterText(find.byKey(const ValueKey('pdf-page-field')), '0');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pump();
    expect(r.renders.last, [0, 1400]);
    expect(
      t
          .widget<TextField>(find.byKey(const ValueKey('pdf-page-field')))
          .controller!
          .text,
      '1',
    );
    // The page already held is not rendered again.
    final before = r.renders.length;
    await t.enterText(find.byKey(const ValueKey('pdf-page-field')), '1');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pump();
    expect(r.renders.length, before);
  });

  testWidgets('a zoom step scales the cached page and does not re-render it', (
    t,
  ) async {
    final r = _FakeRender();
    await _mount(t, r);
    final before = r.renders.length;
    await t.tap(find.byKey(const ValueKey('pdf-zoom-in')));
    await t.pump();
    await t.tap(find.byKey(const ValueKey('pdf-zoom-in')));
    await t.pump();
    await t.tap(find.byKey(const ValueKey('pdf-zoom-out')));
    await t.pump();
    expect(r.renders.length, before);
  });

  testWidgets('the pane says it is loading until the first page arrives', (
    t,
  ) async {
    final r = _SlowRender();
    await _mount(t, r);
    expect(find.text(_labels.loading), findsOneWidget);
    expect(find.byKey(const ValueKey('pdf-page-image')), findsNothing);
    r.gate.complete(2);
    await t.pump();
    await t.pump();
    expect(find.text(_labels.loading), findsNothing);
    expect(find.byKey(const ValueKey('pdf-page-image')), findsOneWidget);
  });

  testWidgets('the renderer is closed when the pane goes away', (t) async {
    final r = _FakeRender();
    await _mount(t, r);
    expect(r.closes, 0);
    await t.pumpWidget(const MaterialApp(home: SizedBox()));
    await t.pump();
    expect(r.closes, 1);
  });

  testWidgets(
    'a document the platform refuses shows the unavailable line, not a crash',
    (t) async {
      final r = _FakeRender(failOpen: true);
      await _mount(t, r);
      expect(find.byKey(const ValueKey('pdf-error')), findsOneWidget);
      expect(find.text(_labels.loadError), findsOneWidget);
      expect(find.byKey(const ValueKey('pdf-page-image')), findsNothing);
      await t.pumpWidget(const MaterialApp(home: SizedBox()));
      await t.pump();
      expect(r.closes, 1);
    },
  );
}
