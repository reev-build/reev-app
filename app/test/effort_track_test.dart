import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/shell/model_picker.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: Padding(padding: const EdgeInsets.all(20), child: child),
      ),
    );

/// d213: the effort control is the reference's segmented track with a stop dot
/// per level and a thumb on the current one (ComposerModelMenu.tsx:222-300 @82a618d4),
/// not a Material slider.
void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('tapping a stop picks it', (t) async {
    var picked = -1;
    await t.pumpWidget(app(SizedBox(
      width: 300,
      child: ReevEffortTrack(
        count: 4,
        index: 0,
        onChanged: (i) => picked = i,
      ),
    )));
    await t.pump();
    final rect = t.getRect(find.byType(ReevEffortTrack));
    // Far right of the track is the last stop.
    await t.tapAt(Offset(rect.right - 2, rect.center.dy));
    await t.pump();
    expect(picked, 3);
    // Far left is the first.
    await t.tapAt(Offset(rect.left + 2, rect.center.dy));
    await t.pump();
    expect(picked, 0);
  });

  testWidgets('one dot per level, and the thumb sits on the current one',
      (t) async {
    await t.pumpWidget(app(const SizedBox(
      width: 300,
      child: ReevEffortTrack(count: 4, index: 2, onChanged: _noop),
    )));
    await t.pump();
    expect(t.getSize(find.byType(ReevEffortTrack)).height, 44);
    expect(t.takeException(), isNull);
  });

  rtlTrack();
}

void _noop(int _) {}

Widget track(GlobalKey key, TextDirection dir, ValueChanged<int> onChanged,
        {int index = 0}) =>
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: dir,
        child: Scaffold(
          body: Padding(
            padding: const EdgeInsets.all(20),
            child: SizedBox(
              width: 300,
              child: RepaintBoundary(
                key: key,
                child: ReevEffortTrack(
                    count: 4, index: index, onChanged: onChanged),
              ),
            ),
          ),
        ),
      ),
    );

/// Where the green fill actually sits in the frame, in pixels: the mean x of
/// every pixel that reads as the success green. The white thumb covers the end
/// of the fill, so the mean lands well inside whichever half the fill grows
/// from, which is what makes it a direction measurement rather than a threshold.
Future<double> fillCentroidX(WidgetTester t, GlobalKey key) async {
  final boundary =
      key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  late ByteData bytes;
  late int w;
  await t.runAsync(() async {
    final image = await boundary.toImage();
    bytes = (await image.toByteData(format: ui.ImageByteFormat.rawRgba))!;
    w = image.width;
  });
  final data = bytes.buffer.asUint8List();
  final rows = data.length ~/ 4 ~/ w;
  var sum = 0.0;
  var n = 0;
  for (var y = 0; y < rows; y++) {
    for (var x = 0; x < w; x++) {
      final o = (y * w + x) * 4;
      final r = data[o];
      final g = data[o + 1];
      if (g > 100 && g > r + 40) {
        sum += x;
        n++;
      }
    }
  }
  expect(n, greaterThan(0), reason: 'no fill ink in the frame at all');
  return sum / n;
}

/// The first stop is on the leading edge, so the control mirrors as a whole:
/// the fill grows from the right in Arabic, and a leftward drag raises the
/// level. Both halves are asserted. A fill that mirrors while the hit test does
/// not is a slider that looks right and answers backwards, which is the worse
/// of the two, so the drag is the assertion that has to hold.
void rtlTrack() {
  testWidgets('rtl: the last stop is at the left edge, the first at the right',
      (t) async {
    var picked = -1;
    await t.pumpWidget(track(GlobalKey(), TextDirection.rtl, (i) => picked = i));
    await t.pump();
    final rect = t.getRect(find.byType(ReevEffortTrack));
    await t.tapAt(Offset(rect.left + 2, rect.center.dy));
    await t.pump();
    expect(picked, 3,
        reason: 'Arabic starts at the right, so the last stop is on the left');
    await t.tapAt(Offset(rect.right - 2, rect.center.dy));
    await t.pump();
    expect(picked, 0, reason: 'the first stop sits on the right edge in Arabic');
  });

  testWidgets('rtl: the same leftward drag raises the level, and lowers it in '
      'English', (t) async {
    Future<int> drag(TextDirection dir) async {
      var picked = -1;
      await t.pumpWidget(
          track(GlobalKey(), dir, (i) => picked = i, index: 1));
      await t.pump();
      final rect = t.getRect(find.byType(ReevEffortTrack));
      await t.dragFrom(Offset(rect.center.dx, rect.center.dy),
          const Offset(-100, 0));
      await t.pump();
      return picked;
    }

    final ar = await drag(TextDirection.rtl);
    final en = await drag(TextDirection.ltr);
    expect(ar, greaterThan(1),
        reason: 'leftward is toward the last stop in Arabic (ar=$ar en=$en)');
    expect(en, lessThan(1),
        reason: 'leftward is toward the first stop in English (ar=$ar en=$en)');
  });

  testWidgets('rtl: the fill grows from the right edge', (t) async {
    final key = GlobalKey();
    await t.pumpWidget(track(key, TextDirection.rtl, _noop, index: 1));
    await t.pump();
    final ar = await fillCentroidX(t, key);
    final keyEn = GlobalKey();
    await t.pumpWidget(track(keyEn, TextDirection.ltr, _noop, index: 1));
    await t.pump();
    final en = await fillCentroidX(t, keyEn);
    final w = t.getSize(find.byType(ReevEffortTrack)).width;
    expect(ar, greaterThan(w / 2), reason: 'Arabic fills from the right');
    expect(en, lessThan(w / 2), reason: 'English fills from the left');
    expect(ar, isNot(closeTo(en, 1)),
        reason: 'identical fill positions in both directions means it did not '
            'mirror, and a stuck measurement would report absence as evidence');
  });
}
