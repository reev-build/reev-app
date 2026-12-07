import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

/// Row 59: the reference caps a reply's headings at body+4 and keeps them
/// semibold (messageMarkdownHeadingClassNames,
/// packages/ui/src/components/ai-elements/message.tsx:461-468 @82a618d4). These
/// assertions fail on the 1.6/1.4/1.25 scale at w700 this replaced.
MdTheme theme() => const MdTheme(
      text: Color(0xFF111111),
      muted: Color(0xFF777777),
      link: Color(0xFF2255CC),
      codeBg: Color(0xFFF3F3F3),
      codeHeaderBg: Color(0xFFEAEAEA),
      border: Color(0xFFDDDDDD),
      inlineCodeBg: Color(0xFFEFEFEF),
      quoteBar: Color(0xFFCCCCCC),
      syntax: <String, Color>{},
    );

TextStyle? styleOf(InlineSpan span, String needle) {
  if (span is TextSpan) {
    if ((span.text ?? '').contains(needle) && span.style != null) return span.style;
    for (final c in span.children ?? const <InlineSpan>[]) {
      final s = styleOf(c, needle);
      if (s != null) return s;
    }
  }
  return null;
}

void main() {
  test('the heading ladder is body+4 / body+2 / body, not a 1.6x scale', () {
    final t = theme();
    final sizes = [
      for (var l = 1; l <= 6; l++) markdownHeadingStyle(t, l).fontSize,
    ];
    expect(sizes, [
      t.fontSize + 4,
      t.fontSize + 2,
      t.fontSize,
      t.fontSize,
      t.fontSize,
      t.fontSize,
    ], reason: 'h1 is body+4, h2 body+2, h3-h6 body size');
    expect(sizes.first, lessThan(t.fontSize * 1.6),
        reason: 'the scale this replaced put h1 at 1.6x body');

    final weights = [
      for (var l = 1; l <= 6; l++) markdownHeadingStyle(t, l).fontWeight,
    ];
    expect(weights, [
      FontWeight.w600,
      FontWeight.w600,
      FontWeight.w600,
      FontWeight.w600,
      FontWeight.w500,
      FontWeight.w400,
    ], reason: 'semibold through h4, medium at h5, normal at h6');
  });

  testWidgets('a rendered h1 is body+4 and semibold', (tester) async {
    final t = theme();
    await tester.pumpWidget(Directionality(
      textDirection: TextDirection.ltr,
      child: MarkdownView(text: '# Big title', theme: t),
    ));
    await tester.pump();
    final rich = tester
        .widgetList<RichText>(find.byType(RichText))
        .firstWhere((r) => r.text.toPlainText().contains('Big title'));
    final style = styleOf(rich.text, 'Big title');
    expect(style, isNotNull);
    expect(style!.fontSize, t.fontSize + 4);
    expect(style.fontWeight, FontWeight.w600);
  });
}
