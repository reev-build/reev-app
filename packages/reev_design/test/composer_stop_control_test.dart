import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// The Stop control while a turn runs (report row 36).
///
/// The reference draws it as a separate `variant="secondary"` icon button with
/// a filled square, in place of the send slot, never as the send circle
/// recoloured: ConversationComposer.tsx:2838-2852 @82a618d4 - `showStopControl`
/// ? `<Button variant="secondary" size="icon-md" className="rounded-full">
/// <SquareIcon className="size-4 fill-current" /></Button>` : the send button.
/// Ours used to recolour the send circle to the destructive red and swap in a
/// `Icons.stop_rounded` glyph, so Stop read as the same control in another
/// colour.
Widget _host(
  ReevComposerController c, {
  bool running = true,
  ReevComposerCardStyle? style,
}) =>
    MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevComposer(
          controller: c,
          hint: 'Message',
          sendLabel: 'Send',
          stopLabel: 'Stop',
          attachLabel: 'Attach',
          onSend: () {},
          onStop: () {},
          running: running,
          cardStyle: style,
        ),
      ),
    );

/// The circle the control paints: the circular Container rendered at [size].
Container _circle(WidgetTester t, double size) {
  final f = find.byWidgetPredicate((w) =>
      w is Container &&
      w.decoration is BoxDecoration &&
      (w.decoration! as BoxDecoration).shape == BoxShape.circle);
  for (final el in f.evaluate()) {
    final one = find.byElementPredicate((x) => identical(x, el));
    if (t.getSize(one) == Size(size, size)) return el.widget as Container;
  }
  fail('no circular Container rendered at $size');
}

/// The filled square inside the circle.
Container _square(WidgetTester t) => t.widget<Container>(
      find.byWidgetPredicate((w) {
        if (w is! Container) return false;
        final d = w.decoration;
        return d is BoxDecoration &&
            d.shape == BoxShape.rectangle &&
            d.borderRadius == BorderRadius.circular(2);
      }),
    );

void main() {
  final colors = ReevTheme.zaiLight().extension<ReevColors>()!;

  testWidgets('Stop is a secondary square, not a recoloured send circle',
      (t) async {
    await t.pumpWidget(_host(ReevComposerController()));

    final circle = _circle(t, 36);
    expect((circle.decoration! as BoxDecoration).color, colors.secondary,
        reason: 'Stop takes the secondary surface, the reference variant');

    final square = _square(t);
    expect(t.getSize(find.byWidget(square)), const Size(18, 18),
        reason: 'half the 36dp control, the reference size-4 in icon-md');
    expect((square.decoration! as BoxDecoration).color, colors.foreground);

    expect(find.byIcon(Icons.stop_rounded), findsNothing,
        reason: 'the glyph is the square, not a stop icon');
    expect(find.byIcon(Icons.arrow_upward), findsNothing,
        reason: 'a running turn shows Stop alone in the slot');
  });

  testWidgets('a host style still wins over the secondary default',
      (t) async {
    await t.pumpWidget(_host(
      ReevComposerController(),
      style: const ReevComposerCardStyle(
        fill: Color(0xFF101010),
        radius: 20,
        stopFill: Color(0xFF1A1A1A),
        stopIconColor: Color(0xFFE6E6E6),
        stopIconSize: 12.5,
      ),
    ));

    expect((_circle(t, 36).decoration! as BoxDecoration).color,
        const Color(0xFF1A1A1A));
    final square = _square(t);
    expect(t.getSize(find.byWidget(square)), const Size(12.5, 12.5));
    expect((square.decoration! as BoxDecoration).color,
        const Color(0xFFE6E6E6));
  });

  testWidgets('an idle composer still shows the send arrow', (t) async {
    await t.pumpWidget(_host(ReevComposerController(), running: false));
    expect(find.byIcon(Icons.arrow_upward), findsOneWidget);
    expect(find.byIcon(Icons.stop_rounded), findsNothing);
  });
}
