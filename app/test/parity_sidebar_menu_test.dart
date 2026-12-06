import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// Parity renders for the reference action-sheet shots (sidebar-menu, en and
/// ar-rtl), the pair the sidebar rows pair does not cover.
///
/// Reference: shots/sidebar_menu_{en,ar_rtl}_dark.png, 1080x1920 at 3x, which
/// is a 360x640 screen. Captured at 360x640 with devicePixelRatio 1 for the
/// same reason as parity_sidebar_test.dart: the harness compares against the
/// shot's own logical size instead of resizing across two aspect ratios.
///
/// Measured against the reference (both directions): title block 36px, row
/// 48px, first row's label centred 60px below the sheet's top edge, 6px bottom
/// pad, sheet 330px tall with its top edge at y=310. Ours draws the same block,
/// the same 48px rows and the same pad, and is 282px tall: exactly one row
/// short. That row is "Mark as unread", which the hub cannot do yet (no unread
/// command - see the header comment in task_context_menu.dart), so the only
/// expected difference here is that one row and the 48px of sheet it moves.
///
/// Do not close that gap with a row, and do not wrap the sheet in a scroll
/// view to "make it fit": the modal cap at this height is 360px and five rows
/// plus the title and pad come to 282, so nothing overflows. Seven rows would
/// (378px), which is not a shape this sheet has.
void main() {
  setUpAll(loadReevTestFonts);

  Future<void> shoot(
      WidgetTester t, String lang, TextDirection dir, String title, String out) async {
    t.view.physicalSize = const Size(360, 640);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final nav = GlobalKey<NavigatorState>();
    await t.pumpWidget(MaterialApp(
      navigatorKey: nav,
      theme: ReevTheme.zaiDark(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      builder: (c, child) => Directionality(
        textDirection: dir,
        child: MediaQuery(
          data: MediaQuery.of(c).copyWith(disableAnimations: true),
          child: child!,
        ),
      ),
      home: const Scaffold(body: SizedBox.expand()),
    ));
    await t.pump();
    showTaskActionsSheet(
      context: nav.currentContext!,
      taskId: 's1',
      title: title,
      pinned: true,
      onRename: (_) async {},
      onPin: (_) async {},
      onArchive: () async {},
      onDelete: () async {},
    );
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/$out.png'),
    );
  }

  testWidgets('parity sidebar menu ltr', (t) async {
    await shoot(t, 'en', TextDirection.ltr, 'Fix the login redirect bug',
        'parity_sidebar_menu_ltr');
  });

  testWidgets('parity sidebar menu rtl', (t) async {
    await shoot(t, 'ar', TextDirection.rtl, 'إصلاح خطأ إعادة التوجيه',
        'parity_sidebar_menu_rtl');
  });
}
