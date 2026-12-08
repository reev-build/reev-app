import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/task_context_menu.dart';
import 'package:reev_app/sidebar/task_search_sheet.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

const _tasks = [
  SidebarTask(id: 'a', title: 'Fix the login redirect bug on mobile'),
  SidebarTask(id: 'b', title: 'Write release notes'),
];

Widget _wrap(Widget child, {String lang = 'en'}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: Locale(lang),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('long-press on a task row fires onTaskAction', (t) async {
    final calls = <String>[];
    await t.pumpWidget(_wrap(ReevSidebar(
      tasks: _tasks,
      onNewTask: () {},
      onAutomations: () {},
      onMarketplace: () {},
      onOpenTask: (_) {},
      onSettings: () {},
      onTaskAction: (id) => calls.add(id),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.longPress(find.byKey(const ValueKey('sb.task.a')));
    await t.pump();
    expect(calls, ['a']);
  });

  testWidgets('actions sheet lists rename, copy id, archive - never delete',
      (t) async {
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
            context: ctx,
            taskId: 'a',
            title: 'Fix the login redirect bug on mobile',
            onRename: (_) async {},
            onDelete: () async {},
            onArchive: () async {}),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('taskctx.rename')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.copySessionId')), findsOneWidget);
    expect(find.byKey(const ValueKey('taskctx.archive')), findsOneWidget);
    // The reference row menu archives only (TaskActionMenuContent.tsx:109-121);
    // permanent delete is not one long-press away from the list.
    expect(find.byKey(const ValueKey('taskctx.delete')), findsNothing);
  });

  testWidgets('the model trajectory row opens the sheet when a caller can', (t) async {
    var opened = 0;
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
            context: ctx,
            taskId: 'a',
            title: 'Fix the login redirect bug on mobile',
            onRename: (_) async {},
            onModelTrajectory: () => opened++),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    // The reference's own row and label (TaskActionMenuContent.tsx:210-222,
    // taskList.viewModelTrajectory).
    expect(find.byKey(const ValueKey('taskctx.modelTrajectory')), findsOneWidget);
    expect(find.text('View model trajectory'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('taskctx.modelTrajectory')));
    await t.pumpAndSettle();
    expect(opened, 1);
  });

  testWidgets('no model trajectory row when nothing can open it', (t) async {
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskActionsSheet(
            context: ctx,
            taskId: 'a',
            title: 'Fix the login redirect bug on mobile',
            onRename: (_) async {}),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('taskctx.modelTrajectory')), findsNothing);
  });

  testWidgets('rename dialog confirms trimmed new title', (t) async {
    String? renamed;
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskRenameDialog(
            context: ctx, initial: 'Old', onConfirm: (v) async => renamed = v),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    await t.enterText(find.byType(ReevTextField), '  New name  ');
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pumpAndSettle();
    expect(renamed, 'New name');
  });

  testWidgets('rename dialog does not call confirm on unchanged title',
      (t) async {
    var calls = 0;
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskRenameDialog(
            context: ctx, initial: 'Old', onConfirm: (v) async => calls++),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    await t.testTextInput.receiveAction(TextInputAction.done);
    await t.pumpAndSettle();
    expect(calls, 0);
  });

  testWidgets('delete dialog confirms then runs onDelete', (t) async {
    var deleted = 0;
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskDeleteDialog(
            context: ctx, title: 'Fix bug', onConfirm: () async => deleted++),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    await t.tap(find.text('Delete'));
    await t.pumpAndSettle();
    expect(deleted, 1);
  });

  testWidgets('search sheet filters by title and opens a task', (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    String? opened;
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskSearchSheet(
            context: ctx,
            projects: const [],
            looseTasks: _tasks,
            onOpenTask: (id) => opened = id),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    expect(find.text('Write release notes'), findsOneWidget);
    await t.enterText(
        find.byKey(const ValueKey('tasksearch.input')), 'release');
    await t.pumpAndSettle();
    expect(find.text('Fix the login redirect bug on mobile'), findsNothing);
    await t.tap(find.text('Write release notes'));
    await t.pumpAndSettle();
    expect(opened, 'b');
  });

  testWidgets('search sheet shows the empty state', (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskSearchSheet(
            context: ctx,
            projects: const [],
            looseTasks: _tasks,
            onOpenTask: (_) {}),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    await t.enterText(
        find.byKey(const ValueKey('tasksearch.input')), 'zzz-no-match');
    await t.pumpAndSettle();
    expect(find.text('No tasks found'), findsOneWidget);
  });

  testWidgets('L: search sheet builds only visible rows for 1000 tasks', (t) async {
    t.view.physicalSize = const Size(390 * 3, 844 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final many = [
      for (var i = 0; i < 1000; i++) SidebarTask(id: 'm$i', title: 'Task number $i'),
    ];
    await t.pumpWidget(_wrap(Builder(
      builder: (ctx) => FilledButton(
        onPressed: () => showTaskSearchSheet(
            context: ctx, projects: const [], looseTasks: many, onOpenTask: (_) {}),
        child: const Text('open'),
      ),
    )));
    await t.pump(const Duration(milliseconds: 100));
    await t.tap(find.text('open'));
    await t.pumpAndSettle();
    final built = find.byType(ReevSidebarTaskRow).evaluate().length;
    // ignore: avoid_print
    print('SEARCH_COUNT built rows: $built of 1000');
    expect(built, lessThan(30));
    expect(built, greaterThan(0));
  });
}
