import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/widgets/new_task_sheet.dart';

Widget _app(Widget home) => MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: ReevTheme.zaiDark(),
      home: Scaffold(body: home),
    );

void main() {
  testWidgets('2000 projects and 2000 tasks build a screen of rows',
      (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(NewTaskSheet(
      projects: [
        for (var i = 0; i < 2000; i++)
          NewTaskProjectEntry(id: 'p$i', name: 'project $i', taskCount: 1),
      ],
      tasks: [
        for (var i = 0; i < 2000; i++)
          NewTaskItemEntry(id: 't$i', title: 'task $i', timeLabel: '1m'),
      ],
    )));
    await t.pump();
    await t.pump(const Duration(milliseconds: 200));
    final projects = find.textContaining('project ').evaluate().length;
    expect(projects, lessThan(40), reason: '$projects project rows built');
    expect(find.text('project 0'), findsOneWidget);
    expect(find.text('project 1999'), findsNothing);
    // Static chrome still builds.
    expect(find.byKey(const Key('new-task-button')), findsOneWidget);
    expect(find.byKey(const Key('tasks-group')), findsNothing,
        reason: 'past 2000 project rows, the tasks header is off screen');
  });

  testWidgets('a few projects and tasks all build', (t) async {
    t.view.physicalSize = const Size(360, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(const NewTaskSheet(
      projects: [
        NewTaskProjectEntry(id: 'p1', name: 'alpha', taskCount: 1),
        NewTaskProjectEntry(id: 'p2', name: 'beta', taskCount: 1),
      ],
      tasks: [
        NewTaskItemEntry(id: 't1', title: 'first', timeLabel: '1m'),
        NewTaskItemEntry(id: 't2', title: 'second', timeLabel: '2m'),
      ],
    )));
    await t.pump();
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('alpha'), findsOneWidget);
    expect(find.text('beta'), findsOneWidget);
    expect(find.text('first'), findsOneWidget);
    expect(find.text('second'), findsOneWidget);
    expect(find.byKey(const Key('tasks-group')), findsOneWidget);
  });
}
