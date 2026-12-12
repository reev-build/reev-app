import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_test_support/testing.dart';

const _tasks = [
  SidebarTask(id: 'a', title: 'Fix the login redirect bug on mobile', running: true),
  SidebarTask(id: 'b', title: 'إصلاح مشكلة تسجيل الدخول في النسخة المحمولة'),
  SidebarTask(id: 'c', title: ''),
];

/// The most a sidebar master may differ from its render, as a fraction of the
/// image's pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is
/// 0.01%).
///
/// The sidebar is how a person finds a session again: the task titles, the
/// running dot, the project groups. A row that moves or a title that truncates
/// differently is a defect, not a shape that is roughly right, and at the
/// framework default of 0.01 it would pass.
const double sidebarGoldenTolerance = 0.0001;

void main() {
  setUpAll(loadReevTestFonts);
  setUpAll(() => useBoundedGolden('test/sidebar_test.dart',
      tolerance: sidebarGoldenTolerance));

  Future<List<String>> mount(WidgetTester t, String lang, double w, double h,
      {double scale = 1,
      bool dark = true,
      List<SidebarProject> projects = const []}) async {
    t.view.physicalSize = Size(w * 3, h * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final calls = <String>[];
    await t.pumpWidget(MaterialApp(
      theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      builder: (c, child) => MediaQuery(
          data: MediaQuery.of(c).copyWith(
              textScaler: TextScaler.linear(scale), disableAnimations: true),
          child: child!),
      home: Scaffold(
        body: SizedBox(
          width: w * 0.86,
          child: ReevSidebar(
            tasks: _tasks,
            projects: projects,
            selectedId: 'a',
            accountLabel: 'ahmed@example.com',
            onNewTask: () => calls.add('new'),
            onAutomations: () => calls.add('auto'),
            onMarketplace: () => calls.add('market'),
            onOpenTask: (id) => calls.add('task:$id'),
            onNewTaskInProject: (pid) => calls.add('newIn:$pid'),
            onSettings: () => calls.add('settings'),
            onSearch: () => calls.add('search'),
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 100));
    return calls;
  }

  // An index that fails to load leaves the list empty. Before this, that was
  // indistinguishable from "you have no tasks": no message, nothing to retry.
  testWidgets('index error says so and offers Retry where the list would be',
      (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    var retried = 0;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: SizedBox(
          width: 390 * 0.86,
          child: ReevSidebar(
            tasks: const [],
            indexError: true,
            onRetry: () => retried++,
            onNewTask: () {},
            onAutomations: () {},
            onMarketplace: () {},
            onOpenTask: (_) {},
            onSettings: () {},
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.byKey(const ValueKey('sb.indexError')), findsOneWidget);
    expect(find.text('Remote connection unavailable'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('sb.indexRetry')));
    expect(retried, 1);
  });

  testWidgets('callbacks fire', (t) async {
    final calls = await mount(t, 'en', 390, 844);
    for (final k in ['sb.newTask', 'sb.automations', 'sb.marketplace', 'sb.task.b', 'sb.search', 'sb.settings']) {
      await t.tap(find.byKey(ValueKey(k)));
    }
    expect(calls, ['new', 'auto', 'market', 'task:b', 'search', 'settings']);
  });

  testWidgets('untitled task falls back to the localized label', (t) async {
    await mount(t, 'en', 390, 844);
    final ctx = t.element(find.byType(ReevSidebar));
    expect(
        find.descendant(
            of: find.byKey(const ValueKey('sb.task.c')),
            matching: find.text(ctx.r.taskListUntitled)),
        findsOneWidget);
  });

  testWidgets('sidebar meets android a11y guidelines', (t) async {
    final handle = t.ensureSemantics();
    await mount(t, 'en', 390, 844);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    handle.dispose();
  });

  testWidgets('icon buttons have 44px hit areas and labels', (t) async {
    final h = t.ensureSemantics();
    await mount(t, 'en', 390, 844);
    for (final k in ['sb.search', 'sb.settings']) {
      final s = t.getSize(find.descendant(of: find.byKey(ValueKey(k)), matching: find.byType(SizedBox)).first);
      expect(s.width, greaterThanOrEqualTo(44));
      expect(s.height, greaterThanOrEqualTo(44));
    }
    expect(find.bySemanticsLabel('Search'), findsOneWidget);
    h.dispose();
  });

  for (final (w, h) in [(390.0, 844.0), (412.0, 915.0), (430.0, 932.0)]) {
    for (final l in ['ar', 'en']) {
      testWidgets('no overflow $l ${w}x$h at 1.0 and 2.0 text scale', (t) async {
        await mount(t, l, w, h);
        expect(t.takeException(), isNull);
        if (w == 390) {
          // What this master proves, and what it does not: the layout is RTL
          // under the Arabic locale. It cannot prove the copy came from the
          // catalog, because at 390 the ungrouped sidebar draws no catalog
          // text at all - neither sidebarNewTask nor settingsTitle is in the
          // frame (measured, not assumed). The Arabic catalog copy is covered
          // by sidebar_grouped_ar and by the settings section guard.
          await expectLater(find.byType(ReevSidebar), matchesGoldenFile('goldens/sidebar_$l.png'));
        }
      });
      testWidgets('2.0x text scale $l ${w}x$h', (t) async {
        await mount(t, l, w, h, scale: 2);
        expect(t.takeException(), isNull);
      });
    }
  }

  // The one frame where the ungrouped sidebar's labels are visible. Every other
  // sidebar golden is cut at 390 (or 360 for the parity frames), where the
  // labels are not drawn at all, so no frame in this repo had ever shown them -
  // which is why the hole survived every earlier sweep.
  testWidgets('wide sidebar ar: labels visible 900x700', (t) async {
    await mount(t, 'ar', 900, 700);
    expect(t.takeException(), isNull);
    // The control is the task-list header, not the settings row: at 900 the
    // ungrouped sidebar draws new task, marketplace, automations and the
    // task-list header, and settings is reached from the account row rather
    // than a nav row of its own.
    expectArabicRender(t,
        subject: find.byType(ReevSidebar),
        text: lookupReevL10n(const Locale('ar')).taskListTitle);
    await expectLater(find.byType(ReevSidebar),
        matchesGoldenFile('goldens/sidebar_wide_ar_900x700.png'));
  });

  group('grouped by project', () {
    const grouped = [
      SidebarProject(id: 'p1', name: 'reev-app', pinned: true, tasks: [
        SidebarTask(id: 'a', title: 'Fix the login redirect bug on mobile', running: true, time: '2m'),
        SidebarTask(id: 'b', title: 'Review the migration plan', time: '1h', unread: true),
      ]),
      SidebarProject(id: 'ws:w2', name: 'otlobx-backend', hostTag: 'work-mac', tasks: [
        SidebarTask(id: 'd', title: 'Deploy v2.1', time: '3h'),
      ]),
    ];

    testWidgets('renders project headers and tasks, no TASK LIST band', (t) async {
      await mount(t, 'en', 390, 844, projects: grouped);
      expect(t.takeException(), isNull);
      expect(find.text('reev-app'), findsWidgets);
      expect(find.text('otlobx-backend'), findsOneWidget);
      expect(find.text('Deploy v2.1'), findsOneWidget);
      expect(find.text('TASK LIST'), findsNothing);
    });

    testWidgets('task tap opens the session', (t) async {
      final calls = await mount(t, 'en', 390, 844, projects: grouped);
      await t.tap(find.text('Deploy v2.1'));
      expect(calls, contains('task:d'));
    });

    for (final l in ['ar', 'en']) {
      testWidgets('golden grouped $l', (t) async {
        await mount(t, l, 390, 844, projects: grouped);
        expect(t.takeException(), isNull);
        if (l == 'ar') {
          // The grouped view drops the settings row, so the control here is
          // the new-task button, which both views draw.
          expectArabicRender(t,
              subject: find.byType(ReevSidebar),
              text: lookupReevL10n(const Locale('ar')).sidebarNewTask);
        }
        await expectLater(find.byType(ReevSidebar),
            matchesGoldenFile('goldens/sidebar_grouped_$l.png'));
      });
      testWidgets('no overflow grouped $l at 2.0x', (t) async {
        await mount(t, l, 390, 844, projects: grouped, scale: 2);
        expect(t.takeException(), isNull);
      });
    }
  });
}
