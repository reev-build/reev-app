import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/pdf_render_preview.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// A 1x1 PNG, so Image.memory has real bytes to decode.
final Uint8List _png = Uint8List.fromList(const [
  0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, //
  0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
  0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00,
  0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0xFC, 0xCF, 0xC0, 0x50,
  0x0F, 0x00, 0x04, 0x85, 0x01, 0x80, 0x84, 0xA9, 0x8C, 0x21, 0x00, 0x00,
  0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
]);

/// Page 1 of packages/reev_pdf_preview/test/sample.pdf, rendered by poppler's
/// pdftoppm at 150 dpi: 1241x1754, an A4 page. Real pixels from a real PDF, so
/// the frame below shows a page rather than a square.
Uint8List _pageBytes() => File('test/fixtures/pdf_page_1.png').readAsBytesSync();
const _pageW = 1241.0, _pageH = 1754.0;

const _labels = PdfRenderLabels(
  previousPage: 'Previous page',
  nextPage: 'Next page',
  pageInput: 'Page number',
  zoomIn: 'Zoom in',
  zoomOut: 'Zoom out',
  loading: 'Loading PDF...',
  failed: 'Failed to load PDF',
  noData: 'No PDF data',
);

/// Stands in for the `reev/pdf` channel: records what the widget asked for.
class _FakeRender implements PdfRenderChannel {
  _FakeRender({
    this.count = 3,
    this.failOpen = false,
    Uint8List? bytes,
    this.noBitmap = false,
    this.renderError,
    this.hang = false,
  }) : bytes = bytes ?? _png;

  final int count;
  final bool failOpen;
  final Uint8List? bytes;

  /// The renderer answers a page with nothing at all.
  final bool noBitmap;
  final Object? renderError;
  final bool hang;
  final List<String> opens = [];
  final List<List<int>> renders = [];
  int closes = 0;

  @override
  Future<int> open(String path) async {
    opens.add(path);
    if (failOpen) {
      throw PlatformException(code: 'pdf_error', message: 'not a document');
    }
    if (hang) return Completer<int>().future;
    return count;
  }

  @override
  Future<Uint8List?> render(int index, int widthPx) async {
    renders.add([index, widthPx]);
    if (renderError != null) throw renderError!;
    return noBitmap ? null : bytes;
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

Future<void> _mount(
  WidgetTester t,
  PdfRenderChannel renderer, {
  Size size = const Size(360, 640),
}) async {
  t.view.physicalSize = size;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: PdfRenderPreview(
          path: '/w/paper.pdf',
          labels: _labels,
          renderer: renderer,
        ),
      ),
    ),
  );
  await t.pump();
  await t.pump();
}

/// The PNG is decoded by the engine's real codec, which the fake async clock
/// does not advance. Without this the frame is a blank pane, and a golden taken
/// from it would be a picture of nothing.
Future<void> _decodeImage(WidgetTester t) async {
  await t.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 80)));
  await t.pumpAndSettle();
}

void main() {
  setUpAll(loadReevTestFonts);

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
    // A page count of a document that has not opened yet is not a page count.
    expect(find.byKey(const ValueKey('pdf-page-count')), findsNothing);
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

  testWidgets('a real page is drawn in the pane at 360x640', (t) async {
    final r = _FakeRender(bytes: _pageBytes());
    await _mount(t, r);
    await _decodeImage(t);
    expect(t.takeException(), isNull);
    expect(find.byKey(const ValueKey('pdf-page-image')), findsOneWidget);
    expect(find.text(' / 3'), findsOneWidget);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/pdf_preview_page_360x640.png'),
    );
  });

  testWidgets('at zoom 1 the page is fitted to the pane, not drawn at bitmap '
      'size', (t) async {
    final r = _FakeRender(bytes: _pageBytes());
    await _mount(t, r);
    await _decodeImage(t);
    final img = find.byKey(const ValueKey('pdf-page-image'));
    final fitted = t.getRect(img);
    // Drawn at bitmap size the page would be 1241 wide in a 360px pane, which
    // is the top-left corner of the page rather than the page.
    expect(fitted.width, closeTo(360, 1));
    expect(fitted.height, closeTo(360 * _pageH / _pageW, 2));
    await t.tap(find.byKey(const ValueKey('pdf-zoom-in')));
    await t.pumpAndSettle();
    expect(t.getRect(img).width, closeTo(450, 1));
    expect(t.takeException(), isNull);
  });

  testWidgets(
    'a document the platform refuses shows the failed line and its reason',
    (t) async {
      final r = _FakeRender(failOpen: true);
      await _mount(t, r);
      expect(find.byKey(const ValueKey('pdf-error')), findsOneWidget);
      expect(find.text(_labels.failed), findsOneWidget);
      expect(find.text('not a document'), findsOneWidget);
      expect(find.byKey(const ValueKey('pdf-page-image')), findsNothing);
      // A broken file must never read like a feature that is not there.
      expect(find.textContaining('unavailable'), findsNothing);
      await t.pumpWidget(const MaterialApp(home: SizedBox()));
      await t.pump();
      expect(r.closes, 1);
    },
  );

  testWidgets('a renderer that opens no pages does not sit on loading', (
    t,
  ) async {
    final r = _FakeRender(count: 0);
    await _mount(t, r);
    expect(find.text(_labels.failed), findsOneWidget);
    expect(find.text(_labels.noData), findsOneWidget);
    expect(find.text(_labels.loading), findsNothing);
  });

  testWidgets('a page with no bitmap does not sit on loading', (t) async {
    final r = _FakeRender(noBitmap: true);
    await _mount(t, r);
    expect(find.text(_labels.failed), findsOneWidget);
    expect(find.text(_labels.noData), findsOneWidget);
    expect(find.text(_labels.loading), findsNothing);
  });

  testWidgets('a page that fails to render names its reason', (t) async {
    final r = _FakeRender(
      renderError:
          PlatformException(code: 'render', message: 'page 2 is damaged'),
    );
    await _mount(t, r);
    expect(find.text(_labels.failed), findsOneWidget);
    expect(find.text('page 2 is damaged'), findsOneWidget);
    expect(find.text(_labels.loading), findsNothing);
  });

  testWidgets('a Java throwable arrives as its reason, not as its class name', (
    t,
  ) async {
    final r = _FakeRender(
      failOpen: true,
      renderError: null,
    );
    await _mount(t, _ReasonRender());
    expect(
      find.text('cannot open /w/paper.pdf: not a valid PDF document'),
      findsOneWidget,
    );
    expect(find.textContaining('java.io.IOException'), findsNothing);
    expect(r.opens, isEmpty);
  });

  testWidgets('the failure surface fits a phone in both directions', (
    t,
  ) async {
    for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
      t.view.physicalSize = const Size(360, 640);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiDark(),
          builder: (c, child) =>
              Directionality(textDirection: dir, child: child!),
          home: Scaffold(
            body: PdfRenderPreview(
              path: '/w/paper.pdf',
              labels: _labels,
              renderer: _ReasonRender(),
            ),
          ),
        ),
      );
      await t.pump();
      await t.pump();
      expect(find.text(_labels.failed), findsOneWidget);
      expect(t.takeException(), isNull,
          reason: 'no overflow in the $dir failure surface');
    }
  });

  testWidgets('the page controls read left to right in Arabic too', (t) async {
    t.view.physicalSize = const Size(360, 640);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('ar'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        home: Builder(
          builder: (ctx) {
            final r = ctx.r;
            return Scaffold(
              body: PdfRenderPreview(
                path: '/w/paper.pdf',
                renderer: _FakeRender(bytes: _pageBytes()),
                labels: PdfRenderLabels(
                  previousPage: r.codeViewerPdfPreviousPage,
                  nextPage: r.codeViewerPdfNextPage,
                  pageInput: r.codeViewerPdfPageInput,
                  zoomIn: r.codeViewerPdfZoomIn,
                  zoomOut: r.codeViewerPdfZoomOut,
                  loading: r.codeViewerPdfLoading,
                  failed: r.codeViewerPdfLoadError,
                  noData: r.codeViewerPdfNoData,
                ),
              ),
            );
          },
        ),
      ),
    );
    await t.pump();
    await t.pump();
    await _decodeImage(t);
    expect(t.takeException(), isNull,
        reason: 'no overflow in the Arabic toolbar');
    // The control row does not mirror, so the chevrons must not either.
    final prev = t.widget<IconButton>(find.byKey(const ValueKey('pdf-prev')));
    final next = t.widget<IconButton>(find.byKey(const ValueKey('pdf-next')));
    expect((prev.icon as Icon).icon, Icons.chevron_left);
    expect((next.icon as Icon).icon, Icons.chevron_right);
    expect(t.getRect(find.byKey(const ValueKey('pdf-prev'))).left,
        lessThan(t.getRect(find.byKey(const ValueKey('pdf-next'))).left));
    // The catalog's own Arabic label for the field, not a guessed one.
    expect(find.text('رقم الصفحة'), findsOneWidget);
    expect(
      t.getRect(find.byKey(const ValueKey('pdf-page-field'))).width,
      greaterThanOrEqualTo(80),
      reason: 'the field must fit the Arabic label it carries',
    );
  });
}

/// A platform failure that carries the throwable's own text, the way the
/// Android side does.
class _ReasonRender implements PdfRenderChannel {
  @override
  Future<int> open(String path) async => throw PlatformException(
        code: 'open',
        message:
            'java.io.IOException: cannot open /w/paper.pdf: not a valid PDF document',
      );
  @override
  Future<Uint8List?> render(int index, int widthPx) async => null;
  @override
  Future<void> close() async {}
}
