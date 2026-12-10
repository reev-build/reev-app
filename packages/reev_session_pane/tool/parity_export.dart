// Not a regression test: exports DPR 1 PNGs for the parity audit.
// Run: PARITY_OUT=/tmp/parity flutter test tool/parity_export.dart
import 'dart:io';
import 'dart:ui' as ui;
import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import '../test/support/shipped_rows.dart';

void main() {
  final out = Platform.environment['PARITY_OUT'];
  if (out == null) return;
  final cells = [
    for (final th in ['dark', 'light']) for (final dir in ['ltr', 'rtl']) (th, dir)
  ];
  for (final (th, dir) in cells) {
    testWidgets('parity $th $dir', (t) async {
      t.view.physicalSize = const Size(390, 844);
      t.view.devicePixelRatio = 1.0;
      addTearDown(t.view.reset);
      final ar = dir == 'rtl';
      final st = transcriptFixture(rtl: ar);
      final key = GlobalKey();
      await t.pumpWidget(RepaintBoundary(
        key: key,
        child: MaterialApp(
          debugShowCheckedModeBanner: false,
          locale: Locale(ar ? 'ar' : 'en'),
          theme: th == 'dark' ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
          supportedLocales: const [Locale('en'), Locale('ar')],
          localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
          home: SessionPane(rowBuilder: shippedRowBuilder(), controller: FixtureController(st),
            markdownBuilder: fixtureMarkdown,
            host: SessionPaneHost(onToggleSidebar: () {}, onNewTask: () {}, onToggleTerminal: () {}, onToggleSidePane: () {}, onOpenWorkspace: () {}, onForkMessage: (_) {}, onEditUserMessage: (_) {}),
          ),
        ),
      ));
      await t.pump(const Duration(milliseconds: 300));
      Future<void> save(String name) async {
        await t.runAsync(() async {
          final b = key.currentContext!.findRenderObject() as RenderRepaintBoundary;
          final img = await b.toImage(pixelRatio: 2.0);
          final bd = await img.toByteData(format: ui.ImageByteFormat.png);
          File('$out/${name}__${th}__${dir}__1.0__390x844.png').writeAsBytesSync(bd!.buffer.asUint8List());
        });
      }
      // The timeline's own Scrollable, not "the only Scrollable under the
      // timeline key". The list is an ancestor of every row, and a row may
      // carry a scrollable of its own: the fixture's display-math block
      // scrolls horizontally (pane_markdown.dart _mathBlock), a worktree
      // output block scrolls vertically (marker_rows.dart). So the
      // descendants are not one, and asking for the single state throws
      // "Bad state: Too many elements" - four cells, zero PNGs.
      // The first descendant is the list's own, because every row is inside it.
      final sc = t.state<ScrollableState>(find
          .descendant(
              of: find.byKey(const Key('timeline')),
              matching: find.byType(Scrollable))
          .first);
      // And it is the vertical list. If a row's scroller were first instead,
      // the chat-top shot below would be a second copy of chat-bottom.
      expect(sc.position.axis, Axis.vertical);
      await save('chat-bottom');
      await t.runAsync(() async {
        final b = key.currentContext!.findRenderObject() as RenderRepaintBoundary;
        final full = await b.toImage(pixelRatio: 2.0);
        final r = Rect.fromLTWH(0, 0, 390, 52).deflate(0);
        final rec = ui.PictureRecorder();
        Canvas(rec).drawImageRect(full, Rect.fromLTWH(0, 0, r.width * 2, r.height * 2), Rect.fromLTWH(0, 0, r.width * 2, r.height * 2), Paint());
        final img = await rec.endRecording().toImage((r.width * 2).round(), (r.height * 2).round());
        final bd = await img.toByteData(format: ui.ImageByteFormat.png);
        File('$out/header__${th}__${dir}__1.0__390x844.png').writeAsBytesSync(bd!.buffer.asUint8List());
      });
      await t.runAsync(() async {
        final b = key.currentContext!.findRenderObject() as RenderRepaintBoundary;
        final full = await b.toImage(pixelRatio: 2.0);
        final r = t.getRect(find.byKey(const Key('glass-composer')));
        final src = Rect.fromLTWH(r.left * 2, r.top * 2, r.width * 2, r.height * 2);
        final rec = ui.PictureRecorder();
        Canvas(rec).drawImageRect(full, src, Rect.fromLTWH(0, 0, src.width, src.height), Paint());
        final img = await rec.endRecording().toImage(src.width.round(), src.height.round());
        final bd = await img.toByteData(format: ui.ImageByteFormat.png);
        File('$out/composer-crop__${th}__${dir}__1.0__390x844.png')
            .writeAsBytesSync(bd!.buffer.asUint8List());
      });
      sc.position.jumpTo(sc.position.maxScrollExtent);
      await t.pump(const Duration(milliseconds: 300));
      await save('chat-top');
    });
  }
}
