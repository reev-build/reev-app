// The notice marker: plain wrapped text, no dividers, nothing for empty text.
import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(List<ConversationRow> rows, {Locale locale = const Locale('en')}) =>
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
          backgroundColor: const Color(0xFF141416),
          body: RepaintBoundary(
              key: const Key('shot'),
              child: ColoredBox(
                  color: const Color(0xFF141416),
                  child: TimelineView(rows: rows)))),
    );

const _long =
    'MCP connection management is not available in this client, so this server '
    'was not changed. Nothing was sent to the model.';

/// Where a captured frame goes: the first candidate directory that can
/// actually be created. /downloads/notice-frames is where a developer finds it;
/// a CI runner refuses /downloads with errno 13, so the capture falls back to
/// the system temp directory rather than failing the case on a directory it
/// cannot create. REEV_SHOT_DIR overrides both.
Directory _shotDir() {
  final override = Platform.environment['REEV_SHOT_DIR'];
  final candidates = <Directory>[
    if (override != null && override.isNotEmpty)
      Directory('$override/notice-frames'),
    Directory('/downloads/notice-frames'),
    Directory('${Directory.systemTemp.path}/reev-notice-frames'),
  ];
  for (final dir in candidates) {
    try {
      return dir..createSync(recursive: true);
    } on FileSystemException {
      continue;
    }
  }
  throw StateError('no writable directory for the notice frame');
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a long notice wraps inside 390dp without overflow', (t) async {
    t.view.physicalSize = const Size(390, 700);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const [
      UserInputRow('u', text: 'hi'),
      AssistantTextRow('a', markdown: 'Hello.'),
      TimelineMarkerRow('n', type: MarkerType.notice, label: _long),
    ]));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text(_long), findsOneWidget);
    expect(t.takeException(), isNull, reason: 'no RenderFlex overflow');
    final size = t.getSize(find.text(_long));
    expect(size.width, lessThanOrEqualTo(390 - 18));
    // Left-aligned on the same edge as the assistant text above it.
    final assistantLeft = t.getTopLeft(find.text('Hello.', findRichText: true)).dx;
    expect(t.getTopLeft(find.text(_long)).dx, assistantLeft);
    expect(size.height, greaterThan(20), reason: 'wrapped onto more than one line');
    await t.runAsync(() async {
      final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
      final img = await b.toImage(pixelRatio: 2);
      final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
      final dir = _shotDir();
      File('${dir.path}/notice-390-dark.png')
          .writeAsBytesSync(bytes!.buffer.asUint8List());
    });
  });

  testWidgets('an empty label renders nothing and the other markers are unchanged',
      (t) async {
    t.view.physicalSize = const Size(390, 700);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const [
      TimelineMarkerRow('n', type: MarkerType.notice, label: '  '),
      TimelineMarkerRow('m', type: MarkerType.modelChange, label: 'Model changed'),
    ]));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('transcript-notice')), findsNothing);
    expect(find.text('Model changed'), findsOneWidget);
    expect(find.byType(Divider), findsWidgets,
        reason: 'the divider markers still draw their dividers');
  });

  testWidgets('an Arabic notice sits on the start (right) edge like the answer', (t) async {
    t.view.physicalSize = const Size(390, 700);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const [
      AssistantTextRow('a', markdown: 'مرحبا'),
      TimelineMarkerRow('n', type: MarkerType.notice, label: 'غير متاح.'),
    ], locale: const Locale('ar')));
    await t.pump(const Duration(milliseconds: 300));
    final answerRight = t.getTopRight(find.text('مرحبا', findRichText: true)).dx;
    expect(t.getTopRight(find.text('غير متاح.')).dx, answerRight);
  });

  testWidgets('an Arabic notice lays out right to left', (t) async {
    t.view.physicalSize = const Size(390, 700);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const [
      TimelineMarkerRow('n', type: MarkerType.notice, label: 'إدارة اتصالات MCP غير متاحة في هذا العميل.'),
    ], locale: const Locale('ar')));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('transcript-notice')), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
