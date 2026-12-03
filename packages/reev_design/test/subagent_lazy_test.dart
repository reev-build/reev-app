import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

const _labels = (
  queued: 'Queued',
  running: 'Running',
  done: 'Done',
  failed: 'Failed',
  canceled: 'Canceled',
);

List<ReevSubagent> _roots(int n, {int kids = 0}) => [
  for (var i = 0; i < n; i++)
    ReevSubagent(
      id: 'a$i',
      name: 'agent $i',
      detail: 'working on $i',
      status: i.isEven ? ReevSubagentStatus.done : ReevSubagentStatus.queued,
      children: [
        for (var k = 0; k < kids; k++)
          ReevSubagent(id: 'a$i-$k', name: 'child $i/$k', status: ReevSubagentStatus.failed),
      ],
    ),
];

Widget _app(TextDirection dir, Widget body) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    backgroundColor: const Color(0xFF111111),
    body: Align(
      alignment: Alignment.topLeft,
      child: RepaintBoundary(
        key: const Key('shot'),
        child: SizedBox(width: 390, height: 700, child: body),
      ),
    ),
  ),
);

ReevSubagentTree _tree(List<ReevSubagent> r, {bool scrollable = false, EdgeInsetsGeometry padding = EdgeInsets.zero}) =>
    ReevSubagentTree(
      roots: r,
      statusLabels: _labels,
      cancelLabel: 'Cancel',
      scrollable: scrollable,
      padding: padding,
    );

void main() {
  testWidgets('lazy: 2000 subagents build only the visible rows', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TextDirection.ltr, _tree(_roots(2000), scrollable: true)));
    final built = find.byType(ReevBadge).evaluate().length;
    // ignore: avoid_print
    print('SUBAGENT_COUNT built rows: $built of 2000');
    expect(built, greaterThan(0));
    expect(built, lessThan(30));
  });

  testWidgets('collapse hides children in the lazy tree', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TextDirection.ltr, _tree(_roots(2, kids: 2), scrollable: true)));
    expect(find.text('child 0/0'), findsOneWidget);
    // One tap on the first root's expand icon collapses it.
    await t.tap(find.byIcon(Icons.expand_more_rounded).first);
    await t.pump();
    expect(find.text('child 0/0'), findsNothing);
    expect(find.text('child 1/0'), findsOneWidget);
  });

  for (final dir in TextDirection.values) {
    testWidgets('lazy render is pixel-identical to the column (${dir.name})', (t) async {
      t.view.physicalSize = const Size(390, 800);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      Future<List<int>> shot(Widget w) async {
        await t.pumpWidget(_app(dir, w));
        await t.pump(const Duration(milliseconds: 100));
        final boundary = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
        return (await t.runAsync(() async {
          final img = await boundary.toImage();
          final data = await img.toByteData(format: ui.ImageByteFormat.rawRgba);
          return data!.buffer.asUint8List().toList();
        }))!;
      }

      final r = _roots(4, kids: 2);
      const pad = EdgeInsetsDirectional.all(ReevSpacing.s4);
      final eager = await shot(ListView(padding: pad, children: [_tree(r)]));
      final lazy = await shot(_tree(r, scrollable: true, padding: pad));
      expect(lazy.length, eager.length);
      expect(lazy, eager);
    });
  }
}
