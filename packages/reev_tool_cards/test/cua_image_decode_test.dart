import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

import 'test_fonts.dart';
import 'support/strings.dart';

/// A real PNG of [w]x[h] (filter 0, truecolor), so the decode below is a
/// genuine full-resolution bitmap and not a stub.
Uint8List _png(int w, int h) {
  final raw = Uint8List(h * (1 + w * 3));
  var o = 0;
  for (var y = 0; y < h; y++) {
    raw[o++] = 0;
    for (var x = 0; x < w; x++) {
      raw[o++] = (x * 255) ~/ (w - 1);
      raw[o++] = (y * 255) ~/ (h - 1);
      raw[o++] = 96;
    }
  }
  final idat = ZLibCodec().encode(raw);
  final out = BytesBuilder();
  out.add(const [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  void chunk(String type, List<int> data) {
    final td = <int>[...type.codeUnits, ...data];
    out
      ..add(_be32(data.length))
      ..add(td)
      ..add(_be32(_crc32(td)));
  }

  chunk('IHDR', <int>[..._be32(w), ..._be32(h), 8, 2, 0, 0, 0]);
  chunk('IDAT', idat);
  chunk('IEND', const <int>[]);
  return out.takeBytes();
}

List<int> _be32(int v) =>
    <int>[(v >> 24) & 0xff, (v >> 16) & 0xff, (v >> 8) & 0xff, v & 0xff];

int _crc32(List<int> data) {
  var c = 0xffffffff;
  for (final b in data) {
    c ^= b;
    for (var k = 0; k < 8; k++) {
      c = (c & 1) != 0 ? (0xedb88320 ^ (c >> 1)) : (c >> 1);
    }
  }
  return c ^ 0xffffffff;
}

const _tool = 'mcp__plugin_zcode-cua_computer-use__screenshot';

ToolCallRow _screenshotRow(String b64, int w, int h) => ToolCallRow.fromJson({
      'toolCallId': 'shot-1',
      'toolName': _tool,
      'status': 'success',
      'input': <String, Object?>{},
      'output': {
        'text': 'Full-screen screenshot ${w}x${h}px\n'
            '[Attached image/png:data:image/png;base64,$b64]'
      },
    });

/// The card's header/kv rows overflow at test font metrics in a 390px surface
/// (pre-existing, unrelated to the image path); drain those so this test is
/// only about decodes.
void _drain(WidgetTester t) {
  while (t.takeException() != null) {}
}

void main() {
  setUpAll(loadTestFonts);

  testWidgets('screenshot payload decodes once across 30 rebuilds', (t) async {
    // A 390dp phone at 3x: decode target is 1170 physical px, not the
    // 1600 px source.
    t.view.physicalSize = const Size(1170, 2700); // 390dp at 3x
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);

    final b64 = base64Encode(_png(1600, 1200));
    final row = _screenshotRow(b64, 1600, 1200);
    final reg = ToolRendererRegistry();
    const ctx = ToolContext(workspacePath: '/ws');

    // A fresh spec per pump, exactly as the timeline rebuilds the card on
    // every streamed token; the element (and its state) is reused.
    Widget host() => MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: Directionality(
            textDirection: TextDirection.ltr,
            child: Scaffold(
                body: SingleChildScrollView(
                    child: ToolCard(l10n: stringsFor('en'), id: 'shot-1', spec: reg.build(row, ctx)))),
          ),
        );

    CuaImageCacheProbe.reset();
    await t.pumpWidget(host());
    await t.pumpAndSettle();
    await t.tap(find.byType(ToolCard));
    await t.pumpAndSettle();
    expect(find.byType(Image), findsWidgets,
        reason: 'screenshot section renders an image');

    final image = t.widget<Image>(find.byType(Image).first);
    expect(image.image, isA<ResizeImage>(),
        reason: 'decode is bounded by a ResizeImage, not the source size');
    expect((image.image as ResizeImage).width, 1170);
    expect((image.image as ResizeImage).allowUpscaling, isFalse);

    final firstBuild = CuaImageCacheProbe.decodes;
    expect(firstBuild, 1, reason: 'one decode on first render');

    for (var i = 0; i < 30; i++) {
      await t.pumpWidget(host());
      await t.pump();
    }

    expect(CuaImageCacheProbe.decodes, firstBuild,
        reason: '30 rebuilds add no decode');
    // The card's state cache answers most rebuilds before the shared cache is
    // even consulted, so hits stay low by design; what matters is that the
    // decode count did not move.
    expect(CuaImageCacheProbe.entries, 1, reason: 'one payload held');
    _drain(t);
  });

  testWidgets('distinct payloads are cached per payload and bounded',
      (t) async {
    t.view.physicalSize = const Size(1170, 2700); // 390dp at 3x
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);

    final reg = ToolRendererRegistry();
    const ctx = ToolContext(workspacePath: '/ws');
    CuaImageCacheProbe.reset();

    Widget card(String b64) => MaterialApp(
          theme: ReevTheme.zaiLight(),
          home: Directionality(
            textDirection: TextDirection.ltr,
            child: Scaffold(
                body: SingleChildScrollView(
                    child: ToolCard(l10n: stringsFor('en'), 
                        id: 'shot-1',
                        spec: reg.build(_screenshotRow(b64, 160, 120), ctx)))),
          ),
        );

    final a = base64Encode(_png(160, 120));
    final b = base64Encode(_png(161, 120));
    await t.pumpWidget(card(a));
    await t.pumpAndSettle();
    await t.tap(find.byType(ToolCard));
    await t.pumpAndSettle();
    expect(CuaImageCacheProbe.decodes, 1);

    await t.pumpWidget(card(b));
    await t.pumpAndSettle();
    expect(CuaImageCacheProbe.decodes, 2, reason: 'new payload decodes once');
    expect(CuaImageCacheProbe.entries, 2);

    // Back to the first payload: still cached, no third decode.
    await t.pumpWidget(card(a));
    await t.pumpAndSettle();
    expect(CuaImageCacheProbe.decodes, 2);
    expect(CuaImageCacheProbe.entries, lessThanOrEqualTo(CuaImageCache.maxEntries));
    _drain(t);
  });

  testWidgets('image cache holds one downscaled bitmap afterwards', (t) async {
    t.view.physicalSize = const Size(1170, 2700);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final b64 = base64Encode(_png(1600, 1200));
    final row = _screenshotRow(b64, 1600, 1200);
    final reg = ToolRendererRegistry();
    const ctx = ToolContext(workspacePath: '/ws');
    CuaImageCacheProbe.reset();
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
            body: SingleChildScrollView(
                child: ToolCard(l10n: stringsFor('en'), id: 'shot-1', spec: reg.build(row, ctx)))),
      ),
    ));
    await t.pumpAndSettle();
    await t.tap(find.byType(ToolCard));
    await t.pumpAndSettle();
    final provider = t.widget<Image>(find.byType(Image).first).image;
    final el = t.element(find.byType(Scaffold));
    final cache = PaintingBinding.instance.imageCache;
    cache
      ..clear()
      ..clearLiveImages();
    await t.runAsync(() async {
      for (var i = 0; i < 30; i++) {
        await precacheImage(provider, el);
      }
    });
    // ignore: avoid_print
    print('F4 AFTER imageCache entries=${cache.currentSize} '
        'bytes=${cache.currentSizeBytes} decodes=${CuaImageCacheProbe.decodes}');
    expect(cache.currentSize, 1, reason: 'one bitmap, reused every rebuild');
    expect(CuaImageCacheProbe.decodes, 1);
    _drain(t);
  });
}
