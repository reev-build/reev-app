import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'support/ambient_clock_lint.dart';

const _blue = Color(0xFF4099FF);

List<ReevSidebarProjectData> _projects(bool ar) => [
  ReevSidebarProjectData(
    id: 'p1',
    name: ar ? 'تطبيق ريف' : 'reev-app',
    pinned: true,
    tasks: [
      ReevSidebarTaskData(
        id: 't1',
        title: ar ? 'إصلاح login-fix' : 'Fix login-fix',
        time: ar ? '2 د' : '2m',
        status: _blue,
      ),
      ReevSidebarTaskData(
        id: 't2',
        title: ar ? 'مراجعة الشيفرة' : 'Review the migration plan',
        time: ar ? '1 س' : '1h',
        unread: true,
      ),
    ],
  ),
  ReevSidebarProjectData(
    id: 'p2',
    name: ar ? 'خادم الاختبار test-server' : 'otlobx-backend',
    hostTag: 'work-mac',
    tasks: [
      ReevSidebarTaskData(
        id: 't3',
        title: ar ? 'نشر الإصدار v2.1' : 'Deploy v2.1',
        time: ar ? '3 س' : '3h',
      ),
    ],
  ),
];

Widget _app(
  TextDirection dir,
  bool ar, {
  Set<String> collapsed = const {},
  ValueChanged<String>? onSelect,
}) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    backgroundColor: const Color(0xFF111111),
    body: SafeArea(
      child: SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 8),
        child: ReevSidebarGroupedList(
          projects: _projects(ar),
          collapsedProjectIds: collapsed,
          selectedTaskId: 't1',
          onSelectTask: onSelect,
          onNewChat: (_) {},
          onMore: (_) {},
          newChatLabel: ar ? 'محادثة جديدة' : 'New chat',
          moreLabel: ar ? 'المزيد' : 'More',
          projectsLabel: ar ? 'المشاريع' : 'Projects',
          chatsLabel: ar ? 'محادثات بدون مشروع' : 'Chats',
          looseTasks: [
            ReevSidebarTaskData(
              id: 'c1',
              title: ar ? 'سؤال سريع عن Dart' : 'Quick question about Dart',
              time: ar ? '5 د' : '5m',
            ),
            ReevSidebarTaskData(
              id: 'c2',
              title: ar ? 'فكرة تصميم' : 'Design idea',
              time: ar ? 'أمس' : 'Yesterday',
            ),
            ReevSidebarTaskData(
              id: 'c3',
              title: ar ? 'إصلاح login-fix' : 'Fix login-fix',
              time: ar ? 'أمس' : 'Yesterday',
              projectName: ar ? 'تطبيق ريف' : 'reev-app',
            ),
          ],
        ),
      ),
    ),
  ),
);

void main() {
  for (final dir in TextDirection.values) {
    testWidgets('grouped sidebar golden ${dir.name}', (t) async {
      t.view.physicalSize = const Size(780, 1300);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      await t.pumpWidget(_app(dir, dir == TextDirection.rtl));
      await t.pump(const Duration(milliseconds: 300));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/sidebar_grouped_${dir.name}.png'),
      );
      // The sidebar draws the interaction glyph when the run has one, and its
      // countdown ring ticks off the wall clock unless the shot injects one.
      expectNoAmbientClockReads(t);
    });
  }

  testWidgets('collapse toggles project tasks; counts; select; a11y', (
    t,
  ) async {
    final h = t.ensureSemantics();
    t.view.physicalSize = const Size(780, 1300);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    String? picked;
    await t.pumpWidget(
      _app(TextDirection.ltr, false, onSelect: (id) => picked = id),
    );
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Fix login-fix'), findsNWidgets(2));
    expect(find.text('Deploy v2.1'), findsOneWidget);
    await t.tap(find.text('otlobx-backend'));
    await t.pumpAndSettle();
    expect(find.text('Deploy v2.1'), findsNothing);
    await t.tap(find.text('otlobx-backend'));
    await t.pumpAndSettle();
    expect(find.text('Deploy v2.1'), findsOneWidget);
    await t.tap(find.text('Design idea'));
    expect(picked, 'c2');
    // Loose row listed outside its project shows the project name.
    expect(find.text('reev-app'), findsWidgets);
    await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    h.dispose();
  });

  testWidgets('collapsedProjectIds starts collapsed', (t) async {
    await t.pumpWidget(_app(TextDirection.ltr, false, collapsed: {'p1'}));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Review the migration plan'), findsNothing);
    expect(find.text('Deploy v2.1'), findsOneWidget);
  });

  testWidgets('long press on a row reports the task id', (t) async {
    String? got;
    await t.pumpWidget(
      MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: ReevSidebarGroupedList(
            projects: const [],
            looseTasks: const [ReevSidebarTaskData(id: 'c1', title: 'Hello')],
            projectsLabel: 'Projects',
            chatsLabel: 'Chats',
            onTaskLongPress: (id) => got = id,
          ),
        ),
      ),
    );
    await t.longPress(find.text('Hello'));
    expect(got, 'c1');
  });
}
