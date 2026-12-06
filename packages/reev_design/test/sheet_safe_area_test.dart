import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host({required double bottomInset, List<Widget>? actions}) {
  return MaterialApp(
    theme: ReevTheme.zaiLight(),
    debugShowCheckedModeBanner: false,
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        padding: EdgeInsets.only(bottom: bottomInset),
      ),
      child: Directionality(textDirection: TextDirection.ltr, child: child!),
    ),
    home: Builder(
      builder: (c) => Scaffold(
        body: Center(
          child: TextButton(
            onPressed: () => showReevSheet<void>(
              context: c,
              builder: (_) => ReevSheet(
                actions: actions,
                child: const Text('last row'),
              ),
            ),
            child: const Text('open'),
          ),
        ),
      ),
    ),
  );
}

Future<void> _open(WidgetTester tester) async {
  await tester.tap(find.text('open'));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('sheet with no actions keeps its last row above the bottom inset', (
    tester,
  ) async {
    const inset = 34.0;
    await tester.pumpWidget(_host(bottomInset: inset));
    await _open(tester);

    final screen = tester.getSize(find.byType(MaterialApp));
    final lastRowBottom = tester.getBottomLeft(find.text('last row')).dy;

    // The last row has to clear the gesture bar: its bottom edge sits at least
    // `inset` above the bottom of the screen.
    expect(lastRowBottom, lessThanOrEqualTo(screen.height - inset));
  });

  testWidgets('sheet with actions pads the inset once, not twice', (
    tester,
  ) async {
    const inset = 34.0;
    await tester.pumpWidget(
      _host(
        bottomInset: inset,
        actions: [ReevButton(label: 'Save')],
      ),
    );
    await _open(tester);

    final screen = tester.getSize(find.byType(MaterialApp));
    // Measured on the action's bottom edge, not on its label: the button pads
    // its own label, so the label's bottom sits inside that padding and reads
    // as a second inset when it is not one.
    final actionsBottom = tester
        .getBottomLeft(find.widgetWithText(ReevButton, 'Save'))
        .dy;

    // The actions row carries the inset itself, so its content clears the
    // gesture bar by exactly the sheet padding, not by padding plus inset.
    expect(actionsBottom, lessThanOrEqualTo(screen.height - inset));
    expect(
      actionsBottom,
      greaterThanOrEqualTo(screen.height - inset - ReevSpacing.s4 - 1),
    );
  });
}
