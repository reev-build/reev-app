import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'support/ambient_clock_lint.dart';

Widget _app(TextDirection dir, bool ar, {String? name}) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    backgroundColor: const Color(0xFF111111),
    body: SafeArea(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(
            child: ListView(
              padding: const EdgeInsets.symmetric(horizontal: 4),
              children: [
                ReevSidebarHeading(ar ? 'المثبتة' : 'Pinned'),
                ReevSidebarTaskRow(
                  title: ar
                      ? 'إصلاح login-fix في src/app.ts'
                      : 'Fix login-fix in src/app.ts',
                  time: ar ? '2 د' : '2m',
                  status: const Color(0xFF4099FF),
                  pinned: true,
                  selected: true,
                  onTap: () {},
                ),
                ReevSidebarTaskRow(
                  title: ar
                      ? 'مراجعة الشيفرة'
                      : 'Review the migration plan for the release branch tomorrow morning',
                  time: ar ? '1 س' : '1h',
                  unread: true,
                  onTap: () {},
                ),
                ReevSidebarHeading(ar ? 'اليوم' : 'Today'),
                ReevSidebarTaskRow(
                  title: ar ? 'بدون حالة' : 'No status',
                  onTap: () {},
                ),
              ],
            ),
          ),
          ReevSidebarFooter(
            name: name ?? (ar ? 'أحمد' : 'Ahmed'),
            menuLabel: ar ? 'الحساب' : 'Account',
            settingsLabel: ar ? 'الإعدادات' : 'Settings',
            onSettings: () {},
            entries: [
              ReevMenuEntry(
                id: 'l',
                label: ar ? 'اللغة' : 'Language',
                icon: Icons.language,
              ),
              ReevMenuEntry(
                id: 'out',
                label: ar ? 'خروج' : 'Log out',
                icon: Icons.logout,
                separatorBefore: true,
              ),
            ],
          ),
        ],
      ),
    ),
  ),
);

void main() {
  for (final dir in TextDirection.values) {
    testWidgets('sidebar golden ${dir.name}', (t) async {
      t.view.physicalSize = const Size(780, 1000);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(dir, dir == TextDirection.rtl));
      await t.pump(const Duration(milliseconds: 200));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/sidebar_${dir.name}.png'),
      );
      // The sidebar draws the interaction glyph when the run has one, and its
      // countdown ring ticks off the wall clock unless the shot injects one.
      expectNoAmbientClockReads(t);
    });
  }

  testWidgets('a11y: tap targets, labels; long name does not overflow', (
    t,
  ) async {
    final h = t.ensureSemantics();
    t.view.physicalSize = const Size(780, 1000);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _app(
        TextDirection.ltr,
        false,
        name: 'A very long account display name that must truncate cleanly',
      ),
    );
    await t.pump(const Duration(milliseconds: 200));
    expect(t.takeException(), isNull);
    await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    expect(find.bySemanticsLabel('Settings'), findsOneWidget);
    h.dispose();
  });

  testWidgets('menu opens, separator entry selects', (t) async {
    var out = 0;
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: ReevSidebarFooter(
              name: 'Ahmed',
              menuLabel: 'Account',
              settingsLabel: 'Settings',
              entries: [
                ReevMenuEntry(
                  id: 'out',
                  label: 'Log out',
                  separatorBefore: true,
                  onSelected: () => out++,
                ),
              ],
            ),
          ),
        ),
      ),
    );
    await t.tap(find.text('Ahmed'));
    await t.pumpAndSettle();
    await t.tap(find.text('Log out'));
    await t.pumpAndSettle();
    expect(out, 1);
  });
}
