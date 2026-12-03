import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(int n, double maxH) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  home: Scaffold(
    body: Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: maxH),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Flexible(
              child: ReevLazyShrinkList.builder(
                minItemExtent: 48,
                itemCount: n,
                itemBuilder: (_, i) => ReevPillRow(title: 'row $i'),
              ),
            ),
          ],
        ),
      ),
    ),
  ),
);

void main() {
  testWidgets('long list in a bounded host builds only visible rows', (t) async {
    await t.pumpWidget(_host(1000, 400));
    final built = find.byType(ReevPillRow).evaluate().length;
    // ignore: avoid_print
    print('SHRINK_COUNT built rows: $built of 1000');
    expect(built, lessThan(30));
    expect(t.getSize(find.byType(ListView)).height, 400);
  });

  testWidgets('short list keeps its content height (no gap)', (t) async {
    await t.pumpWidget(_host(3, 400));
    final h = t.getSize(find.byType(ListView)).height;
    expect(h, lessThan(400));
    expect(find.byType(ReevPillRow).evaluate().length, 3);
  });
}
