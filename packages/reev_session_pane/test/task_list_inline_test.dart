// Row 103 (reev-frontend-parity-141): the task list must expand in place and
// stay expanded. The reference renders an inline Plan whose open state is a
// useState (TodoPanel.tsx:51,85 @82a618d4), so scrolling the transcript or a
// new row arriving cannot close it. Ours used a PopupMenuButton, and the popup
// route dismissed on any outside tap or scroll - these tests pin the difference.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget host(SessionPaneController c, {Locale locale = const Locale('en')}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: locale,
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c),
  );
}

void tester(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

void main() {
  testWidgets('task list expands in place and survives scrolling and new rows',
      (t) async {
    tester(t);
    final c = FixtureController(englishFixture());
    await t.pumpWidget(host(c));
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsOneWidget);

    // Scrolling the transcript used to dismiss the popup; the inline panel is
    // outside the scroll view and stays.
    await t.drag(find.byKey(const Key('timeline')), const Offset(0, -300));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsOneWidget,
        reason: 'scrolling the transcript must not close the task list');

    // A new row arriving must not close it either.
    await c.sendText('a new row', const <ComposerChip>[]);
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsOneWidget,
        reason: 'a new row must not close the task list');

    // A tap elsewhere is not a dismissal.
    await t.tapAt(const Offset(206, 860));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsOneWidget,
        reason: 'only the chip toggles the list');

    // The chip is the toggle, both ways.
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsNothing);
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsOneWidget);
  });

  testWidgets('task list is inline under RTL too', (t) async {
    tester(t);
    await t.pumpWidget(
        host(FixtureController(englishFixture()), locale: const Locale('ar')));
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump();
    expect(find.byKey(const Key('tasks-list')), findsOneWidget);
    // The list lives inside the panel's own column, not in an overlay route.
    expect(
        find.ancestor(
            of: find.byKey(const Key('tasks-list')),
            matching: find.byType(TaskListPanel)),
        findsOneWidget);
    expect(Directionality.of(t.element(find.byType(TaskListPanel))),
        TextDirection.rtl);
  });

  testWidgets('expanded list is capped so the composer stays visible',
      (t) async {
    tester(t);
    final many = SessionPaneState(tasks: [
      for (var i = 0; i < 60; i++)
        TaskItem('t$i', 'Task number $i', TaskStatus.pending)
    ]);
    await t.pumpWidget(host(FixtureController(many)));
    await t.tap(find.byKey(const Key('tasks-toggle')));
    await t.pump();
    final list = t.getSize(find.byKey(const Key('tasks-list')));
    expect(list.height, lessThanOrEqualTo(915 * 0.4 + 0.5));
    expect(find.byKey(const Key('composer-field')), findsOneWidget);
  });
}
