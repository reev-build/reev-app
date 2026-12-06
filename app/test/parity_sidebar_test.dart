import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// Parity renders for the reference sidebar shots.
///
/// The reference shots are 1080x1920 at 3x, which is a 360x640 screen. These
/// goldens are captured at 360x640 with devicePixelRatio 1 so the harness can
/// compare them against the shot's own logical size instead of resizing across
/// two different aspect ratios (360x640 is 9:16; the app's other goldens are
/// 390x844). Do not "fix" this to 390x844: the number would stop meaning
/// anything.
const _tasks = [
  SidebarTask(
    id: 'a',
    title: 'Migrate the task index to the new store',
    running: true,
    added: 128,
    removed: 41,
  ),
  SidebarTask(
    id: 'b',
    title: 'Investigate the flaky auth test that only fails on the runner',
  ),
];

void main() {
  setUpAll(loadReevTestFonts);

  Future<void> shoot(WidgetTester t, String lang, TextDirection dir, String out) async {
    t.view.physicalSize = const Size(360, 640);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(MaterialApp(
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
      home: Scaffold(
        body: ReevSidebar(
          tasks: _tasks,
          selectedId: 'a',
          accountLabel: 'ahmed@example.com',
          onNewTask: () {},
          onAutomations: () {},
          onMarketplace: () {},
          onOpenTask: (_) {},
          onSettings: () {},
          onSearch: () {},
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 100));
    await expectLater(
      find.byType(ReevSidebar),
      matchesGoldenFile('goldens/$out.png'),
    );
  }

  testWidgets('parity sidebar rows ltr', (t) async {
    await shoot(t, 'en', TextDirection.ltr, 'parity_sidebar_rows_ltr');
  });

  testWidgets('parity sidebar rows rtl', (t) async {
    await shoot(t, 'ar', TextDirection.rtl, 'parity_sidebar_rows_rtl');
  });

}
