import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _app(Widget home) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: home),
    );

void main() {
  testWidgets('bounded overflow: label pinned, rows built lazily', (t) async {
    t.view.physicalSize = const Size(400, 400);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    var built = 0;
    await t.pumpWidget(_app(
      SizedBox(
        height: 300,
        child: ReevPillList.builder(
          label: 'Section',
          itemCount: 2000,
          itemBuilder: (context, i) {
            built++;
            return ReevPillRow(title: 'row $i');
          },
        ),
      ),
    ));
    await t.pump();
    expect(built, lessThan(60), reason: 'built $built of 2000');
    expect(find.text('Section'), findsOneWidget);
    expect(find.text('row 0'), findsOneWidget);
    expect(find.text('row 1999'), findsNothing);
  });

  testWidgets('short list builds every row, same as the eager list', (t) async {
    t.view.physicalSize = const Size(400, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    var built = 0;
    await t.pumpWidget(_app(
      SizedBox(
        height: 700,
        child: ReevPillList.builder(
          label: 'Section',
          itemCount: 3,
          itemBuilder: (context, i) {
            built++;
            return ReevPillRow(title: 'row $i');
          },
        ),
      ),
    ));
    await t.pump();
    expect(built, 3);
    expect(find.text('row 2'), findsOneWidget);
    // Content-sized: the list does not stretch to fill the 700px host.
    final listBottom = t.getBottomLeft(find.text('row 2')).dy;
    expect(listBottom, lessThan(400));
  });

  testWidgets('unbounded host: builds every row (content-sized path)',
      (t) async {
    var built = 0;
    await t.pumpWidget(_app(
      ListView(
        children: [
          ReevPillList.builder(
            itemCount: 5,
            itemBuilder: (context, i) {
              built++;
              return ReevPillRow(title: 'row $i');
            },
          ),
        ],
      ),
    ));
    await t.pump();
    expect(built, 5);
  });
}
