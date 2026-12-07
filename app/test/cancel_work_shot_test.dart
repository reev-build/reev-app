import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

Widget wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: Align(
          alignment: Alignment.topCenter,
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: SizedBox(
              width: 390,
              child: RepaintBoundary(
                  key: const Key('shot'),
                  child: Column(mainAxisSize: MainAxisSize.min, children: [child])),
            ),
          ),
        ),
      ),
    );

Future<void> shot(WidgetTester t, Widget panel, String out) async {
  t.view.physicalSize = const Size(1170, 900);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  await t.pumpWidget(wrap(panel));
  await t.pump(const Duration(milliseconds: 100));
  await t.runAsync(() async {
    final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
    final img = await b.toImage(pixelRatio: 3);
    final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
    Directory('/tmp/shot').createSync(recursive: true);
    File(out).writeAsBytesSync(bytes!.buffer.asUint8List());
  });
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('running, cancellable work shows Stop', (t) async {
    await shot(
        t,
        ReevStatusPanel(
          running: true,
          onCancelWork: (id) async => null,
          works: const [
            ReevBackgroundWorkItem(
                workId: 'run-7', title: 'Migrate settings to the new schema', kind: 'workflow', settled: 3, total: 5, cancellable: true),
            ReevBackgroundWorkItem(
                workId: 'run-9', title: 'Nightly API contract sweep', kind: 'workflow'),
            ReevBackgroundWorkItem(
                workId: 'work-bash', title: 'pnpm test --filter settings', kind: 'bash'),
          ],
        ),
        '/tmp/shot/cancel_running.png');
  });

  testWidgets('completed work has no Stop', (t) async {
    await shot(
        t,
        ReevStatusPanel(
          running: true,
          onCancelWork: (id) async => null,
          works: const [
            ReevBackgroundWorkItem(
                workId: 'run-7', title: 'Migrate settings to the new schema (finished)', kind: 'workflow', settled: 5, total: 5),
          ],
        ),
        '/tmp/shot/cancel_completed.png');
  });
}
