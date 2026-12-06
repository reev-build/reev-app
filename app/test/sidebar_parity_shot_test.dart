import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// Render evidence for the sidebar row changes (unread dot, diff counts,
/// remote glyph) and the task menu's mark-as-unread entry. Writes PNGs to
/// /downloads/shots/ on a developer's machine (REEV_SHOT_DIR overrides it);
/// a plain `flutter test` run of this file is the capture. A CI runner has no
/// writable /downloads, so the capture falls back to the system temp directory
/// rather than failing the case on a directory it cannot create.
///
/// The remote-unavailable row is a FORCED state: the hub serves local
/// workspaces only and hardcodes connectionState "online", so no running app
/// can reach it. This fixture sets `remoteUnavailable: true` by hand, which
/// means the frame proves the row's shape, not that the app shows it today.
const _tasks = [
  // Long title, no badge: the fade has the full row.
  SidebarTask(
      id: 'a',
      title: 'Migrate the task index to the new schema and backfill every workspace',
      added: 128,
      removed: 41,
      time: '1h'),
  // Long title with the remote badge: the crowded case the fade exists for.
  SidebarTask(
      id: 'b',
      title: 'Investigate the flaky auth test that only fails on the CI runner',
      remoteUnavailable: true,
      time: '3h'),
];

const _tasksAr = [
  SidebarTask(
      id: 'a',
      title: 'ترحيل فهرس المهام إلى المخطط الجديد وإعادة تعبئة كل مساحة عمل',
      added: 128,
      removed: 41,
      time: '1 س'),
  SidebarTask(
      id: 'b',
      title: 'التحقق من اختبار المصادقة المتقطع الذي يفشل فقط على خادم التكامل',
      remoteUnavailable: true,
      time: '3 س'),
];

/// The boundary sits OUTSIDE the MaterialApp on purpose: a modal sheet is a
/// route inside the app's Navigator, so a boundary inside the Scaffold body
/// captures the page behind the sheet and never the sheet itself. That is how
/// both actions-sheet shots came out identical and empty.
Widget _app(Widget child, {required bool ar}) => RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: Locale(ar ? 'ar' : 'en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        builder: (c, child) => Directionality(
            textDirection: ar ? TextDirection.rtl : TextDirection.ltr,
            child: child!),
        home: Scaffold(
          backgroundColor: const Color(0xFF111111),
          body: SafeArea(child: child),
        ),
      ),
    );

/// The capture is the whole app at 360x640, so the sheet is in frame.
void _size(WidgetTester t) {
  t.view.physicalSize = const Size(360, 640);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

ReevSidebar _sidebar(List<SidebarTask> tasks) => ReevSidebar(
      tasks: tasks,
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (_) {},
    );

/// Where a capture goes, first candidate that can actually be created wins:
/// REEV_SHOT_DIR when set, then /downloads/shots (a developer's machine, where
/// the shots are the point), then the system temp directory, because a runner
/// refuses /downloads with errno 13 and a screenshot is not worth a red case.
Directory _shotDir() {
  final override = Platform.environment['REEV_SHOT_DIR'];
  final candidates = <Directory>[
    if (override != null && override.isNotEmpty) Directory('$override/shots'),
    Directory('/downloads/shots'),
    Directory('${Directory.systemTemp.path}/reev-shots'),
  ];
  for (final dir in candidates) {
    try {
      return dir..createSync(recursive: true);
    } on FileSystemException {
      continue;
    }
  }
  throw StateError('no writable directory for the sidebar shots');
}

Future<void> _capture(WidgetTester t, String name) async {
  final b = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
  // toImage and toByteData complete on the engine's real event loop, and a
  // testWidgets body runs in a fake-async zone that never pumps it: awaiting
  // them directly hangs the test forever ("did not complete") instead of
  // failing. runAsync steps outside that zone for exactly these two calls.
  await t.runAsync(() async {
    final img = await b.toImage(pixelRatio: 3);
    final bytes = await img.toByteData(format: ui.ImageByteFormat.png);
    final dir = _shotDir();
    File('${dir.path}/$name.png').writeAsBytesSync(bytes!.buffer.asUint8List());
    img.dispose();
  });
}

void main() {
  setUpAll(loadReevTestFonts);

  for (final ar in [false, true]) {
    testWidgets('sidebar rows ${ar ? 'ar-rtl' : 'en'}', (t) async {
      _size(t);
      await t.pumpWidget(_app(_sidebar(ar ? _tasksAr : _tasks), ar: ar));
      await t.pump(const Duration(milliseconds: 100));
      await _capture(t, 'sidebar_rows_${ar ? 'ar_rtl' : 'en'}_dark');
    });

    testWidgets('actions sheet ${ar ? 'ar-rtl' : 'en'}', (t) async {
      _size(t);
      await t.pumpWidget(_app(
        Builder(
          builder: (ctx) => FilledButton(
            onPressed: () => showTaskActionsSheet(
              context: ctx,
              taskId: 'a',
              title: ar ? 'إصلاح خطأ إعادة التوجيه' : 'Fix the login redirect bug',
              onRename: (_) async {},
              onDelete: () async {},
              pinned: true,
              onPin: (_) async {},
              onArchive: () async {},
              onMarkUnread: () {},
            ),
            child: const Text('open'),
          ),
        ),
        ar: ar,
      ));
      await t.pump(const Duration(milliseconds: 100));
      await t.tap(find.text('open'));
      await t.pumpAndSettle();
      await _capture(t, 'sidebar_menu_${ar ? 'ar_rtl' : 'en'}_dark');
    });
  }
}
