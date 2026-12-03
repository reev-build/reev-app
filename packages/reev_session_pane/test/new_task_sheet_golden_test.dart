import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/widgets/new_task_sheet.dart';

/// Whole-screen goldens for the New task panel, 360x800 logical at dpr
/// 1.0625 (382x850 device px, the reference frame). Left drawer at the
/// measured 75% width (270pt) over a dimmed session backdrop: the session
/// peeks through the 90pt strip on the right, no scrim in the recording
/// (the old app dims the session itself behind the panel; INFERRED a flat
/// 55% dim to match the other sheets). Project/task names are FIXTURE
/// values from the recording; the shipped widget is catalog-driven.

const fixtureProjects = [
  NewTaskProjectEntry(id: 'p1', name: 'otlob', taskCount: 0),
  NewTaskProjectEntry(id: 'p2', name: 'Otlob x', taskCount: 0),
];

const fixtureTasks = [
  NewTaskItemEntry(id: 't1', title: 'ازيك عامل اب', timeLabel: '3m', selected: true),
  NewTaskItemEntry(id: 't2', title: 'ازيك عامل اي', timeLabel: '15m'),
  NewTaskItemEntry(id: 't3', title: 'Hi ب اهداف برشلونه النهارده', timeLabel: '10h'),
];

Widget scene({bool projectsCollapsed = false}) {
  const sz = Size(360, 800);
  return RepaintBoundary(
    key: const Key('shot'),
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiDark(),
      home: MediaQuery(
        data: const MediaQueryData(size: sz),
        child: Scaffold(
          backgroundColor: const Color(0xFF000000),
          body: Stack(children: [
            // Session backdrop: dimmed timeline mock, full width.
            Positioned.fill(
              child: Padding(
                padding: const EdgeInsets.fromLTRB(11, 110, 11, 0),
                child: Opacity(
                  opacity: 0.45,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final w in [250.0, 300.0, 210.0, 320.0, 180.0, 260.0])
                        Padding(
                          padding: const EdgeInsets.only(bottom: 18),
                          child: Container(
                            width: w,
                            height: 13,
                            decoration: BoxDecoration(
                              color: const Color(0xFF2A2A2A),
                              borderRadius: BorderRadius.circular(4),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ),
            NewTaskSheet(
              projects: fixtureProjects,
              tasks: fixtureTasks,
              projectsExpanded: !projectsCollapsed,
            ),
          ]),
        ),
      ),
    ),
  );
}

void main() {
  Future<void> phoneView(WidgetTester t) async {
    const sz = Size(360, 800);
    t.view.physicalSize = Size(sz.width * 1.0625, sz.height * 1.0625);
    t.view.devicePixelRatio = 1.0625;
    addTearDown(t.view.reset);
  }

  testWidgets('new task sheet golden, projects expanded', (t) async {
    await phoneView(t);
    await t.pumpWidget(scene());
    await t.pumpAndSettle();
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/new_task_sheet_dark_360x800.png'));
  });

  testWidgets('new task sheet golden, projects collapsed', (t) async {
    await phoneView(t);
    await t.pumpWidget(scene(projectsCollapsed: true));
    await t.pumpAndSettle();
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/new_task_sheet_collapsed_dark_360x800.png'));
  });

  testWidgets('panel is 75 percent wide with its rows and bar', (t) async {
    await t.pumpWidget(scene());
    await t.pumpAndSettle();
    expect(t.getSize(find.byKey(const Key('new-task-sheet'))).width, 270.0);
    expect(find.byKey(const Key('new-task-button')), findsOneWidget);
    expect(find.byKey(const Key('new-task-marketplace')), findsOneWidget);
    expect(find.byKey(const Key('new-task-automations')), findsOneWidget);
    expect(find.byKey(const Key('projects-group')), findsOneWidget);
    expect(find.byKey(const Key('project-p1')), findsOneWidget);
    expect(find.byKey(const Key('tasks-group')), findsOneWidget);
    expect(find.byKey(const Key('task-t1')), findsOneWidget);
    expect(find.byKey(const Key('agent-button')), findsOneWidget);
    expect(find.text('No tasks yet'), findsNWidgets(2));
  });

  testWidgets('project and task callbacks fire', (t) async {
    String? hit;
    await t.pumpWidget(scene());
    await t.pumpAndSettle();
    // default scene has no callbacks; re-pump with them
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: ReevTheme.zaiDark(),
        home: MediaQuery(
          data: const MediaQueryData(size: Size(360, 800)),
          child: Scaffold(
            body: NewTaskSheet(
              projects: fixtureProjects,
              tasks: fixtureTasks,
              onTaskDelete: (id) => hit = 'del:$id',
              onProjectMenu: (id) => hit = 'menu:$id',
            ),
          ),
        ),
      ),
    ));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const Key('task-delete-t2')));
    await t.pump();
    expect(hit, 'del:t2');
    await t.tap(find.byKey(const Key('project-menu-p1')));
    await t.pump();
    expect(hit, 'menu:p1');
  });
}
