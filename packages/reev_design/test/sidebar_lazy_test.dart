import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

List<ReevSidebarProjectData> _projects(int projects, int tasksEach) => [
  for (var p = 0; p < projects; p++)
    ReevSidebarProjectData(
      id: 'p$p',
      name: 'project $p',
      tasks: [
        for (var i = 0; i < tasksEach; i++)
          ReevSidebarTaskData(id: 'p$p-t$i', title: 'Task $p/$i', time: '${i}m'),
      ],
    ),
];

Widget _app(TextDirection dir, Widget list) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    backgroundColor: const Color(0xFF111111),
    body: Align(alignment: Alignment.topLeft, child: RepaintBoundary(key: const Key('shot'), child: SizedBox(width: 390, height: 600, child: list))),
  ),
);

ReevSidebarGroupedList _list(List<ReevSidebarProjectData> p, {required bool scrollable}) =>
    ReevSidebarGroupedList(
      projects: p,
      scrollable: scrollable,
      padding: const EdgeInsets.symmetric(horizontal: 8),
      projectsLabel: 'Projects',
      chatsLabel: 'Chats',
      looseTasks: const [],
    );

void main() {
  testWidgets('lazy: 2000 tasks build only the visible rows', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TextDirection.ltr, _list(_projects(20, 100), scrollable: true)));
    final built = find.byType(ReevSidebarTaskRow).evaluate().length;
    // ignore: avoid_print
    print('LAZY_COUNT built task rows: $built of 2000');
    expect(built, lessThan(40));
    expect(built, greaterThan(0));
  });

  testWidgets('eager baseline builds every row', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TextDirection.ltr,
        SingleChildScrollView(child: _list(_projects(20, 100), scrollable: false))));
    final built = find.byType(ReevSidebarTaskRow, skipOffstage: false).evaluate().length;
    // ignore: avoid_print
    print('EAGER_COUNT built task rows: $built of 2000');
    expect(built, 2000);
  });

  for (final dir in TextDirection.values) {
    testWidgets('lazy render is pixel-identical to the column (${dir.name})', (t) async {
      t.view.physicalSize = const Size(390, 800);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      Future<List<int>> shot(Widget w) async {
        await t.pumpWidget(_app(dir, w));
        await t.pump(const Duration(milliseconds: 300));
        final boundary = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
        return (await t.runAsync(() async {
          final img = await boundary.toImage();
          final data = await img.toByteData(format: ui.ImageByteFormat.rawRgba);
          return data!.buffer.asUint8List().toList();
        }))!;
      }

      final p = _projects(3, 4);
      final eager = await shot(SingleChildScrollView(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: _list(p, scrollable: false)));
      final lazy = await shot(_list(p, scrollable: true));
      print('LEN ${lazy.length} ${eager.length}');
      expect(lazy.length, eager.length);
      var n = 0, minX = 9999, maxX = -1, minY = 9999, maxY = -1;
      for (var i = 0; i < eager.length; i += 4) {
        if (eager[i] != lazy[i] || eager[i + 1] != lazy[i + 1] || eager[i + 2] != lazy[i + 2]) {
          n++;
          final px = i ~/ 4;
          final x = px % 390, y = px ~/ 390;
          if (x < minX) minX = x;
          if (x > maxX) maxX = x;
          if (y < minY) minY = y;
          if (y > maxY) maxY = y;
        }
      }
      // ignore: avoid_print
      print('DIFF px=$n box=($minX,$minY)-($maxX,$maxY)');
      expect(lazy, eager);
    });
  }

  testWidgets('collapse animates the height and drops the rows', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TextDirection.ltr, _list(_projects(1, 30), scrollable: true)));
    double extent() => t.state<ScrollableState>(find.byType(Scrollable)).position.maxScrollExtent;
    final full = extent();
    expect(full, greaterThan(0));
    await t.tap(find.text('project 0'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 100));
    final mid = extent();
    // ignore: avoid_print
    print('ANIM maxScrollExtent full=$full mid=$mid rows=${find.byType(ReevSidebarTaskRow).evaluate().length}');
    expect(mid, lessThan(full));
    expect(mid, greaterThan(0));
    await t.pumpAndSettle();
    expect(find.byType(ReevSidebarTaskRow).evaluate().length, 0);
    expect(extent(), 0);
    await t.tap(find.text('project 0'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 100));
    final grow = extent();
    // ignore: avoid_print
    print('ANIM expand mid=$grow');
    expect(grow, greaterThan(0));
    expect(grow, lessThan(full));
    await t.pumpAndSettle();
    expect(extent(), full);
  });
}
