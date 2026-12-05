import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/src/pill_menu.dart';
import 'package:reev_design/reev_design.dart';

/// The menu draws the current provider and model (tint, weight, check). It
/// must also say so to a screen reader, or an accessibility capture reports
/// nothing selected even when the drawing is right.
void main() {
  const sections = [
    ReevOptionSection(label: 'Alpha', options: [
      ReevOption(value: 'a|one', label: 'alpha-one'),
      ReevOption(value: 'a|two', label: 'alpha-two'),
    ]),
    ReevOptionSection(label: 'Beta', options: [
      ReevOption(value: 'b|one', label: 'beta-one'),
    ]),
  ];

  Future<void> mount(WidgetTester tester) async {
    tester.view.physicalSize = const Size(390 * 2, 700 * 2);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Align(
          alignment: Alignment.bottomCenter,
          child: ComposerPillMenu<String>(
            semanticLabel: 'Model',
            selected: 'a|one',
            triggerLabel: 'Model',
            sections: sections,
            drillDown: true,
            onSelected: (_) {},
          ),
        ),
      ),
    ));
    await tester.pump();
  }

  testWidgets('the provider holding the pick and the picked model report selected',
      (tester) async {
    final handle = tester.ensureSemantics();
    await mount(tester);
    await tester.tap(find.text('Model'));
    await tester.pumpAndSettle();

    expect(tester.getSemantics(find.text('Alpha')),
        containsSemantics(isSelected: true));
    expect(tester.getSemantics(find.text('Beta')),
        isNot(containsSemantics(isSelected: true)));

    await tester.tap(find.text('Alpha'));
    await tester.pumpAndSettle();
    expect(tester.getSemantics(find.text('alpha-one')),
        containsSemantics(isSelected: true));
    expect(tester.getSemantics(find.text('alpha-two')),
        isNot(containsSemantics(isSelected: true)));
    handle.dispose();
  });
}
