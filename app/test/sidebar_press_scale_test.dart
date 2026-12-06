import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// The reference's mobile project-sidebar header buttons carry
/// `active:scale-95` (MobileProjectSidebarHeader.tsx:40, 50, 84) and nothing
/// else in that component scales on press. This pins the three buttons our
/// header renders to that value, through the painted transform rather than a
/// widget field, and checks the tap still lands.
double _paintedScale(WidgetTester t, Finder button) {
  final transform = t.widget<Transform>(
    find.descendant(of: button, matching: find.byType(Transform)),
  );
  return transform.transform.storage[0];
}

void main() {
  setUpAll(loadReevTestFonts);

  late List<String> calls;
  Future<void> mount(WidgetTester t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    calls = <String>[];
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: SizedBox(
          width: 335,
          child: ReevSidebar(
            tasks: const [SidebarTask(id: 'a', title: 'Fix the login redirect')],
            projects: const [],
            selectedId: 'a',
            accountLabel: 'ahmed@example.com',
            onNewTask: () => calls.add('new'),
            onAutomations: () => calls.add('auto'),
            onMarketplace: () => calls.add('market'),
            onOpenTask: (id) => calls.add('task:$id'),
            onNewTaskInProject: (pid) => calls.add('newIn:$pid'),
            onSettings: () => calls.add('settings'),
            onSearch: () => calls.add('search'),
            onViewMenu: () => calls.add('view'),
            onClose: () => calls.add('close'),
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 100));
  }

  testWidgets('the header buttons scale to 0.95 while held and back on release',
      (t) async {
    await mount(t);
    // Search, view menu and close are the three header buttons the reference
    // gives `active:scale-95`; no other surface in this header scales.
    expect(find.byType(ReevPressScale), findsNWidgets(3));

    for (final (key, call) in [
      ('sb.search', 'search'),
      ('sb.view', 'view'),
      ('sb.close', 'close'),
    ]) {
      final button = find.byKey(ValueKey(key));
      expect(_paintedScale(t, button), 1.0, reason: '$key at rest');

      final g = await t.startGesture(t.getCenter(button));
      await t.pump();
      expect(_paintedScale(t, button), closeTo(0.95, 0.001),
          reason: '$key while held');

      await g.up();
      await t.pump();
      expect(_paintedScale(t, button), closeTo(1.0, 0.001),
          reason: '$key after release');
      expect(calls, contains(call));
    }
  });

  testWidgets('the hit area does not move while the icon scales', (t) async {
    await mount(t);
    final button = find.byKey(const ValueKey('sb.search'));
    final before = t.getRect(button);
    final g = await t.startGesture(t.getCenter(button));
    await t.pump();
    expect(t.getRect(button), before);
    await g.up();
    await t.pump();
  });
}
