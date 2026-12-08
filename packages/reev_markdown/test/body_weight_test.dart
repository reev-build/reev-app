import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

/// Row 58: reply prose is drawn at the plain weight so emphasis is the only
/// thing carrying weight (reference v4/ConversationRowView.tsx:1664 draws the
/// body at text-ui-base with no weight override, and message.tsx:2202-2207
/// gives `strong` font-medium on top of it). Our body was w500.
///
/// The row shipped pinned by 48 re-recorded markdown goldens, which cannot fail
/// on the defect: revert the weight, re-record, and the suite goes green with
/// the old value back. These assertions read the weight itself, so the old
/// w500 fails them with no picture involved.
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
    if ((span.text ?? '').contains(needle) && span.style != null) {
      return span.style;
    }
    for (final c in span.children ?? const <InlineSpan>[]) {
      final s = styleOf(c, needle);
      if (s != null) return s;
    }
  }
  return null;
}

void main() {
  test('prose is the plain weight, not the medium one', () {
    final t = theme();
    expect(t.body.fontWeight, FontWeight.w400,
        reason: 'the body this replaced was w500, which flattened emphasis');
    expect(t.body.fontWeight!.index, lessThan(FontWeight.w500.index));
  });

  testWidgets('a bold run renders heavier than the prose around it',
      (t) async {
    await t.pumpWidget(Directionality(
      textDirection: TextDirection.ltr,
      child: MarkdownView(text: 'plain **bold** tail', theme: theme()),
    ));
    await t.pump();

    final spans = <TextSpan>[];
    for (final w in t.widgetList<RichText>(find.byType(RichText))) {
      void walk(InlineSpan s) {
        if (s is TextSpan) {
          spans.add(s);
          for (final c in s.children ?? const <InlineSpan>[]) {
            walk(c);
          }
        }
      }

      walk(w.text);
    }

    final plain = styleOf(
        spans.firstWhere((s) => (s.text ?? '').contains('plain')), 'plain');
    final bold = styleOf(
        spans.firstWhere((s) => (s.text ?? '').contains('bold')), 'bold');
    expect(plain, isNotNull, reason: 'the prose run is drawn');
    expect(bold, isNotNull, reason: 'the bold run is drawn');
    final plainWeight = plain!.fontWeight ?? theme().body.fontWeight!;
    final boldWeight = bold!.fontWeight ?? plainWeight;
    expect(boldWeight.index, greaterThan(plainWeight.index),
        reason: 'emphasis has to read as emphasis against the body');
  });
}
