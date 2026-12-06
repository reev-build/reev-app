import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/sidebar_sort.dart';
import 'package:reev_app/sidebar/sidebar_view.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart' hide Row;

Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

void main() {
  setUpAll(loadReevTestFonts);

  group('sidebarViewProvider', () {
    test('defaults to by project when nothing is stored', () {
      final c = ProviderContainer();
      addTearDown(c.dispose);
      expect(c.read(sidebarViewProvider), SidebarView.projects);
    });

    test('reads the stored choice, and an unknown value falls back', () {
      final c = ProviderContainer();
      addTearDown(c.dispose);
      final prefs = c.read(prefsRepositoryProvider);
      prefs.setString('reev.sidebar-view', 'recent');
      // A fresh container so the provider builds after the write.
      final c2 = ProviderContainer(overrides: [
        kvStoreProvider.overrideWithValue(prefs.store),
      ]);
      addTearDown(c2.dispose);
      expect(c2.read(sidebarViewProvider), SidebarView.recent);

      prefs.setString('reev.sidebar-view', 'timeline');
      final c3 = ProviderContainer(overrides: [
        kvStoreProvider.overrideWithValue(prefs.store),
      ]);
      addTearDown(c3.dispose);
      expect(c3.read(sidebarViewProvider), SidebarView.projects);
    });
  });

  testWidgets('picking a view persists it and flips the provider', (t) async {
    await t.pumpWidget(ProviderScope(
      child: _wrap(Consumer(builder: (ctx, ref, _) {
        return TextButton(
          key: const ValueKey('pick'),
          onPressed: () => setSidebarView(ref, SidebarView.recent),
          child: const Text('pick'),
        );
      })),
    ));
    await t.pumpAndSettle();

    final container =
        ProviderScope.containerOf(t.element(find.byKey(const ValueKey('pick'))));
    expect(container.read(sidebarViewProvider), SidebarView.projects);

    await t.tap(find.byKey(const ValueKey('pick')));
    await t.pumpAndSettle();

    expect(container.read(sidebarViewProvider), SidebarView.recent);
    expect(container.read(prefsRepositoryProvider).getString('reev.sidebar-view'),
        'recent');
  });

  testWidgets('sheet offers both views, marks the current one, and reports a pick', (t) async {
    SidebarView? picked;
    await t.pumpWidget(_wrap(Builder(builder: (ctx) {
      return TextButton(
        key: const ValueKey('open'),
        onPressed: () => showSidebarViewSheet(
          context: ctx,
          current: SidebarView.projects,
          sort: SidebarSort.manual,
          onPick: (v) => picked = v,
          onSort: (_) {},
        ),
        child: const Text('open'),
      );
    })));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('open')));
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('sb.view.projects')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.view.recent')), findsOneWidget);
    expect(find.text('By project'), findsOneWidget);
    expect(find.text('Recently updated'), findsOneWidget);
    // The check mark sits on the current view only. The sheet now carries two
    // groups, so the frame holds one check per group: this row's, and the sort
    // group's on its current mode.
    final checkInRow = find.descendant(
        of: find.byKey(const ValueKey('sb.view.projects')),
        matching: find.byIcon(Icons.check));
    expect(checkInRow, findsOneWidget);
    expect(find.byIcon(Icons.check), findsNWidgets(2));

    await t.tap(find.byKey(const ValueKey('sb.view.recent')));
    await t.pumpAndSettle();
    expect(picked, SidebarView.recent);
    expect(find.byKey(const ValueKey('sb.view.recent')), findsNothing);
  });

  testWidgets('sidebar shows the view button only when it can open something', (t) async {
    void noop() {}
    ReevSidebar build({VoidCallback? onViewMenu}) => ReevSidebar(
          tasks: const [],
          projects: const [],
          onNewTask: noop,
          onAutomations: noop,
          onMarketplace: noop,
          onOpenTask: (_) {},
          onSettings: noop,
          onTaskAction: (_) {},
          onViewMenu: onViewMenu,
        );

    await t.pumpWidget(_wrap(build()));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('sb.view')), findsNothing);

    var taps = 0;
    await t.pumpWidget(_wrap(build(onViewMenu: () => taps++)));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('sb.view')), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('sb.view')));
    await t.pump(const Duration(milliseconds: 100));
    expect(taps, 1);
  });

  for (final lang in ['ar', 'en']) {
    testWidgets('header fits the extra view button at 2x text scale ($lang)', (t) async {
      t.view.physicalSize = const Size(390 * 3, 844 * 3);
      t.view.devicePixelRatio = 3;
      addTearDown(t.view.reset);
      void noop() {}
      await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: Locale(lang),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        debugShowCheckedModeBanner: false,
        builder: (c, child) => MediaQuery(
            data: MediaQuery.of(c).copyWith(
                textScaler: const TextScaler.linear(2), disableAnimations: true),
            child: child!),
        home: Scaffold(
          body: SizedBox(
            width: 390 * 0.86,
            child: ReevSidebar(
              tasks: const [],
              projects: const [],
              accountLabel: 'ahmed@example.com',
              onNewTask: noop,
              onAutomations: noop,
              onMarketplace: noop,
              onOpenTask: (_) {},
              onSettings: noop,
              onSearch: noop,
              onTaskAction: (_) {},
              onViewMenu: noop,
            ),
          ),
        ),
      ));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      expect(find.byKey(const ValueKey('sb.view')), findsOneWidget);
    });
  }
}
