import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

/// Distinct rows actually built, counted through the per-row span builder: it
/// is called from each code row's build, so the set of indices it sees is the
/// set of rows the list built. Distinct indices, because a row can be built
/// more than once per frame.
final Set<int> builtRows = <int>{};

List<DiffItem> rows(int n) => [
      for (var i = 0; i < n; i++)
        DiffRowItem(
          kind: i.isEven ? DiffLineKind.added : DiffLineKind.context,
          content: 'line ${i + 1} of the patch',
          number: i + 1,
        ),
    ];

Widget host(List<DiffItem> items) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        // The git diff sheet shape: the viewer sits in a Column with no height
        // of its own inside the page scroller.
        body: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              DiffListView(
                items: items,
                fontSize: 13,
                shrinkWrap: true,
                spanBuilder: (content, index, base) {
                  builtRows.add(index);
                  return null;
                },
              ),
            ],
          ),
        ),
      ),
    );

void main() {
  testWidgets('small shrink-wrapped diff still hugs its content', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    builtRows.clear();
    await t.pumpWidget(host(rows(1)));
    await t.pumpAndSettle();
    final one = t.getSize(find.byType(DiffListView)).height;
    builtRows.clear();
    final items = rows(40);
    await t.pumpWidget(host(items));
    await t.pumpAndSettle();
    final size = t.getSize(find.byType(DiffListView));
    // ignore: avoid_print
    print('DIFF small rows=${items.length} built=${builtRows.length} height=${size.height} '
        'rowHeight=$one');
    expect(builtRows.length, 40, reason: 'a small diff builds every row, as before');
    expect(size.height, closeTo(40 * one, 0.5),
        reason: 'still content-sized, one row height per row');
  });

  testWidgets('large shrink-wrapped diff builds only the viewport', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    builtRows.clear();
    final items = rows(2000);
    await t.pumpWidget(host(items));
    await t.pumpAndSettle();
    final size = t.getSize(find.byType(DiffListView));
    // ignore: avoid_print
    print('DIFF large rows=${items.length} built=${builtRows.length} height=${size.height}');
    expect(builtRows.length, lessThan(60),
        reason: 'rows build lazily instead of all 2000 up front');
    expect(size.height, closeTo(800 * 0.6, 1.0),
        reason: 'bounded viewport, 60% of the screen');
  });

  testWidgets('a scroll to the end builds the last row', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    builtRows.clear();
    final items = rows(2000);
    await t.pumpWidget(host(items));
    await t.pumpAndSettle();
    final before = builtRows.length;
    await t.drag(find.byType(DiffListView), const Offset(0, -1200));
    await t.pumpAndSettle();
    // ignore: avoid_print
    print('DIFF after drag built=${builtRows.length} (was $before)');
    expect(builtRows.length, greaterThan(before), reason: 'scrolling builds more rows');
    expect(builtRows.length, lessThan(200), reason: 'still lazy after scrolling');
  });
}
