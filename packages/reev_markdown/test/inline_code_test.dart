import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_markdown/reev_markdown.dart';

Widget host(String text) => MaterialApp(
  home: Directionality(
    textDirection: TextDirection.ltr,
    child: Scaffold(
      body: SingleChildScrollView(
        child: SelectionArea(child: MarkdownView(text: text)),
      ),
    ),
  ),
);

/// Every inline span under every RichText in the tree, in paint order.
List<InlineSpan> allSpans(WidgetTester t) {
  final out = <InlineSpan>[];
  void walk(InlineSpan s) {
    out.add(s);
    if (s is TextSpan) {
      for (final c in s.children ?? const <InlineSpan>[]) {
        walk(c);
      }
    }
  }

  for (final w in t.widgetList<RichText>(find.byType(RichText))) {
    walk(w.text);
  }
  return out;
}

/// The span that carries exactly [code] as its text.
TextSpan codeSpan(WidgetTester t, String code) =>
    allSpans(t).whereType<TextSpan>().firstWhere((s) => s.text == code);

const paragraph = 'Run `npm run build` before you push.';

void main() {
  testWidgets('inline code stays in the text run, so it can be copied', (
    t,
  ) async {
    await t.pumpWidget(host(paragraph));

    // A WidgetSpan would put U+FFFC here instead of the command.
    final text = t
        .widgetList<RichText>(find.byType(RichText))
        .map((w) => w.text.toPlainText())
        .join('\n');
    expect(text, contains('npm run build'));
    expect(text, isNot(contains('\uFFFC')));
  });

  testWidgets('the paragraph still reads as the sentence that was written', (
    t,
  ) async {
    await t.pumpWidget(host(paragraph));

    final text = t
        .widgetList<RichText>(find.byType(RichText))
        .map((w) => w.text.toPlainText())
        .join('\n');
    expect(stripBidiControls(text), contains('Run npm run build before you push.'));
  });

  testWidgets('copying the paragraph yields the command, not a placeholder', (
    t,
  ) async {
    String? copied;
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          copied = (call.arguments as Map)['text'] as String?;
        }
        return null;
      },
    );
    addTearDown(
      () => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        null,
      ),
    );

    await t.pumpWidget(host(paragraph));
    final ctx = t.element(find.byType(MarkdownView));
    await Actions.invoke(ctx, const SelectAllTextIntent(SelectionChangedCause.keyboard));
    await t.pump();
    await Actions.invoke(ctx, CopySelectionTextIntent.copy);
    await t.pump();

    expect(copied, isNotNull, reason: 'nothing reached the clipboard');
    expect(copied, contains('npm run build'));
    expect(copied, isNot(contains('\uFFFC')));
  });

  testWidgets('inline code is drawn as a chip, not bare text', (t) async {
    await t.pumpWidget(host(paragraph));

    final style = codeSpan(t, 'npm run build').style;
    expect(style, isNotNull);
    expect(
      style!.backgroundColor != null || style.background != null,
      isTrue,
      reason: 'inline code must still read as a chip',
    );
    expect(style.fontFamily, contains('mono'));
  });

  testWidgets('no WidgetSpan anywhere in a paragraph with inline code', (
    t,
  ) async {
    await t.pumpWidget(host(paragraph));

    final widgets = allSpans(t).whereType<WidgetSpan>().toList();
    expect(
      widgets,
      isEmpty,
      reason:
          'a WidgetSpan takes the code out of the text run; copy would yield '
          'U+FFFC instead of the command',
    );
  });
}
