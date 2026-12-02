import 'dart:io';
import 'dart:ui' as ui;
import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

SessionPaneState withTasks(bool rtl) {
  final base = transcriptFixture(rtl: rtl);
  final tk = rtl ? arabicFixture().tasks : englishFixture().tasks;
  return SessionPaneState(title: base.title, modelLabel: base.modelLabel, contextUsage: base.contextUsage, rows: base.rows, tasks: tk);
}

void main() {
  final out = Platform.environment['TOOLS_OUT'];
  if (out == null) return;
  for (final rtl in [false, true]) {
    for (final mode in ['finished', 'running', 'expanded', 'tasks-collapsed', 'tasks-expanded']) {
      testWidgets('tools $mode ${rtl ? 'ar' : 'en'}', (t) async {
        t.view.physicalSize = const Size(390, 844);
        t.view.devicePixelRatio = 1.0;
        addTearDown(t.view.reset);
        final key = GlobalKey();
        await t.pumpWidget(RepaintBoundary(
          key: key,
          child: MaterialApp(
            debugShowCheckedModeBanner: false,
            locale: Locale(rtl ? 'ar' : 'en'),
            theme: ReevTheme.zaiDark(),
            supportedLocales: const [Locale('en'), Locale('ar')],
            localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
            home: SessionPane(
              controller: FixtureController(mode.startsWith('tasks') ? withTasks(rtl) : toolsFixture(rtl: rtl, running: mode == 'running')),
              markdownBuilder: fixtureMarkdown,
              host: SessionPaneHost(onToggleSidebar: () {}, onNewTask: () {}, onToggleTerminal: () {}, onToggleSidePane: () {}, onOpenWorkspace: () {}, onForkMessage: (_) {}, onAnchorMessage: (_) {}, onEditUserMessage: (_) {}),
            ),
          ),
        ));
        await t.pump(const Duration(milliseconds: 300));
        if (mode == 'tasks-expanded') {
          await t.tap(find.byKey(const Key('tasks-toggle')));
          await t.pump();
          await t.pump(const Duration(milliseconds: 400));
        }
        if (mode == 'expanded') {
          await t.tap(find.byKey(const Key('worked-for')));
          await t.pump(const Duration(milliseconds: 300));
        }
        await t.runAsync(() async {
          final b = key.currentContext!.findRenderObject() as RenderRepaintBoundary;
          final img = await b.toImage(pixelRatio: 2.0);
          final bd = await img.toByteData(format: ui.ImageByteFormat.png);
          File('$out/tools-$mode-dark__${rtl ? 'rtl' : 'ltr'}__1.0__390x844.png').writeAsBytesSync(bd!.buffer.asUint8List());
        });
      });
    }
  }
}
