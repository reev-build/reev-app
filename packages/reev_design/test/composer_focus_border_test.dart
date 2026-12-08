import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Focus moves the card's hairline to the focused input border (report row 44).
/// Reference ChatPromptEditor.tsx:424 @82a618d4 puts
/// `focus-within:!border-input-border-focused` on the card. Ours wrote a
/// `_focused` flag and never read it, so nothing on screen said the composer
/// had focus.
Widget _host({ReevComposerCardStyle? style, bool focused = false}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevComposer(
          controller: ReevComposerController(),
          hint: 'Message',
          sendLabel: 'Send',
          stopLabel: 'Stop',
          attachLabel: 'Attach',
          onSend: () {},
          cardStyle: style,
          focused: focused,
        ),
      ),
    );

const _style = ReevComposerCardStyle(
  fill: Color(0xFF101010),
  radius: 20,
  border: Color(0xFF1E1E1E),
);

Container _card(WidgetTester t) => t.widget<Container>(
      find.byWidgetPredicate((w) =>
          w is Container &&
          w.decoration is BoxDecoration &&
          (w.decoration! as BoxDecoration).borderRadius ==
              BorderRadius.circular(20)),
    );

BorderSide _side(Container c) =>
    ((c.decoration! as BoxDecoration).border! as Border).top;

void main() {
  final colors = ReevTheme.zaiLight().extension<ReevColors>()!;

  testWidgets('a styled card keeps its hairline until the field has focus',
      (t) async {
    await t.pumpWidget(_host(style: _style));
    expect(_side(_card(t)).color, const Color(0xFF1E1E1E));

    // The host reports focus; reev_composer's view is what watches the field's
    // FocusNode (see send_long_press_hint_test for the wiring).
    await t.pumpWidget(_host(style: _style, focused: true));
    await t.pump();
    expect(_side(_card(t)).color, colors.inputBorderFocused);

    // Width never moves, so focus costs no layout.
    expect(_side(_card(t)).width, 1);
  });

  testWidgets('the glass card swaps its hairline the same way', (t) async {
    await t.pumpWidget(_host());
    expect(t.widget<ReevFakeGlass>(find.byType(ReevFakeGlass)).borderColor,
        isNull);
    await t.pumpWidget(_host(focused: true));
    await t.pump();
    expect(t.widget<ReevFakeGlass>(find.byType(ReevFakeGlass)).borderColor,
        colors.inputBorderFocused);
  });
}
