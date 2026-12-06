// The drag reports a drop and nothing else. The list owns no order: it hands
// the caller the group, that group's drawn order, the row that moved and the
// row it landed on, and the caller writes the sequence.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

Widget _wrap(Widget child, {Locale locale = const Locale('en')}) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: SizedBox(width: 360, child: child)),
    );

ReevSidebarGroupedList _list({
  void Function(String group, List<String> drawn, String moved, String target)?
      onReorder,
  List<ReevSidebarTaskData> tasks = const [
    ReevSidebarTaskData(id: 'a', title: 'Alpha'),
    ReevSidebarTaskData(id: 'b', title: 'Bravo'),
    ReevSidebarTaskData(id: 'c', title: 'Charlie'),
  ],
}) =>
    ReevSidebarGroupedList(
      scrollable: true,
      projects: [ReevSidebarProjectData(id: 'p1', name: 'Project', tasks: tasks)],
      looseTasks: const [],
      projectsLabel: 'PROJECTS',
      chatsLabel: 'TASKS',
      onReorder: onReorder,
      reorderHandleLabel: 'Drag to reorder',
    );

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('no handles until reordering is on', (t) async {
    await t.pumpWidget(_wrap(_list()));
    await t.pumpAndSettle();
    expect(find.byIcon(Icons.drag_handle), findsNothing);
  });

  testWidgets('every unpinned row carries a handle', (t) async {
    await t.pumpWidget(_wrap(_list(onReorder: (_, __, ___, ____) {})));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('sb.drag.a')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.drag.b')), findsOneWidget);
    expect(find.byKey(const ValueKey('sb.drag.c')), findsOneWidget);
  });

  testWidgets('a pinned row neither drags nor accepts a drop', (t) async {
    await t.pumpWidget(_wrap(_list(
      onReorder: (_, __, ___, ____) {},
      tasks: const [
        ReevSidebarTaskData(id: 'p', title: 'Pinned', pinned: true),
        ReevSidebarTaskData(id: 'a', title: 'Alpha'),
      ],
    )));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('sb.drag.p')), findsNothing);
    expect(find.byKey(const ValueKey('sb.drag.a')), findsOneWidget);
  });

  // A drag handle is exactly the element that ends up on the wrong edge in
  // RTL. The row is a Row inside the ambient Directionality, so the handle
  // should be on the trailing edge in both directions: right in LTR, left in
  // RTL. Measured, not asserted from the widget tree, because the constant is
  // right and the drawing can still be wrong.
  for (final (name, locale, rtl) in [
    ('ltr', const Locale('en'), false),
    ('rtl', const Locale('ar'), true),
  ]) {
    testWidgets('the handle sits on the trailing edge in $name', (t) async {
      await t.pumpWidget(_wrap(_list(onReorder: (_, __, ___, ____) {}),
          locale: locale));
      await t.pumpAndSettle();
      final handle = t.getCenter(find.byKey(const ValueKey('sb.drag.a')));
      final row = t.getRect(find.byType(ReevSidebarTaskRow).first);
      if (rtl) {
        expect(handle.dx, lessThan(row.center.dx),
            reason: 'RTL: the handle belongs on the left of the row');
      } else {
        expect(handle.dx, greaterThan(row.center.dx),
            reason: 'LTR: the handle belongs on the right of the row');
      }
    });
  }

  testWidgets('dragging a handle onto another row reports the drop', (t) async {
    String? group, moved, target;
    List<String>? drawn;
    await t.pumpWidget(_wrap(_list(onReorder: (g, d, m, to) {
      group = g;
      drawn = d;
      moved = m;
      target = to;
    })));
    await t.pumpAndSettle();

    final from = t.getCenter(find.byKey(const ValueKey('sb.drag.a')));
    final to = t.getCenter(find.text('Charlie'));
    final g = await t.startGesture(from);
    await t.pump(const Duration(milliseconds: 20));
    await g.moveTo(Offset(from.dx, from.dy + 12));
    await t.pump();
    await g.moveTo(to);
    await t.pump();
    await g.up();
    await t.pumpAndSettle();

    expect(moved, 'a');
    expect(target, 'c');
    expect(group, 'p1');
    // The drawn order of the group, pinned rows left out, so the caller can
    // hand it straight to the write-back rule.
    expect(drawn, ['a', 'b', 'c']);
  });
}
