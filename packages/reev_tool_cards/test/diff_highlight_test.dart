import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'support/strings.dart';
import 'test_fonts.dart';

/// One Edit row for `lib/src/diff_view.dart`, in the shape a real card has: a
/// single hunk with a header, added rows, removed rows and context. The rows
/// carry every token class the highlighter colours - keywords, a string, a
/// number and a comment - so the golden shows the inks, not just the tint.
ToolCallRow _row() => ToolCallRow.fromJson(const {
  'toolCallId': 't65',
  'toolName': 'Edit',
  'status': 'success',
  'input': {'file_path': '/ws/lib/src/diff_view.dart'},
  'output': {
    'text': 'ok',
    'display': {
      'kind': 'file_diff',
      'filePath': '/ws/lib/src/diff_view.dart',
      'additions': 5,
      'deletions': 2,
      'structuredPatch': [
        {
          'oldStart': 18,
          'newStart': 18,
          'lines': [
            '   final items = <DiffItem>[];',
            '-  for (final line in lines) {',
            '-    items.add(DiffRowItem(content: line));',
            '+  for (var i = 0; i < lines.length; i++) {',
            '+    final omitted = omittedCount(lines[i]);',
            "+    if (omitted != null) items.add(DiffNoteItem('\$omitted lines'));",
            '+    // the note keeps its own row',
            '+    items.add(DiffRowItem(content: lines[i], number: i + 1));',
            '   }',
          ],
        },
      ],
    },
  },
});

/// The whole card, header row and diff body, so a mirrored layout shows next to
/// the LTR code it holds.
Widget _card({required bool arabic}) {
  final l = stringsFor(arabic ? 'ar' : 'en');
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiDark(),
    home: Directionality(
      textDirection: arabic ? TextDirection.rtl : TextDirection.ltr,
      child: Scaffold(
        body: Padding(
          padding: const EdgeInsets.all(12),
          child: ToolCard(
            id: 't65',
            l10n: l,
            spec: ToolRendererRegistry().build(
              _row(),
              ToolContext(workspacePath: '/ws', l10n: l),
            ),
          ),
        ),
      ),
    ),
  );
}

/// Every span drawn in the card, flattened.
List<TextSpan> _spans(WidgetTester t) {
  final out = <TextSpan>[];
  void walk(InlineSpan s) {
    if (s is TextSpan) {
      if (s.text != null) out.add(s);
      for (final c in s.children ?? const <InlineSpan>[]) {
        walk(c);
      }
    }
  }

  for (final w in t.widgetList<Text>(find.byType(Text))) {
    final span = w.textSpan;
    if (span != null) walk(span);
  }
  return out;
}

TextSpan? _span(WidgetTester t, String text) {
  for (final s in _spans(t)) {
    if (s.text == text) return s;
  }
  return null;
}

void main() {
  setUpAll(loadTestFonts);

  testWidgets('a dart path colours keywords, strings, numbers and comments',
      (t) async {
    await t.pumpWidget(_card(arabic: false));
    await t.pump();
    // The card arrives closed; open it, because the spans its body draws are
    // the surface this asserts.
    await t.tap(find.byType(InkWell).first);
    await t.pump(const Duration(milliseconds: 250));

    final keyword = _span(t, 'final');
    expect(keyword, isNotNull, reason: 'no keyword span was drawn');
    expect(keyword!.style?.fontWeight, FontWeight.w600);

    final comment = _span(t, '// the note keeps its own row');
    expect(comment, isNotNull, reason: 'no comment span was drawn');
    expect(comment!.style?.fontStyle, FontStyle.italic);

    final string = _span(t, "'\$omitted lines'");
    expect(string, isNotNull, reason: 'no string span was drawn');

    // The three inks are distinct: this is highlighting, not one colour.
    final inks = {
      keyword!.style?.color,
      comment!.style?.color,
      string!.style?.color,
    };
    expect(inks, hasLength(3));
  });

  testWidgets('the language comes from the patch path, not from the lines',
      (t) async {
    // 'def' is a python keyword and not a dart one. The same line, under a .py
    // path, is coloured; under a .dart path it is not. Nothing about the line
    // itself changes between the two.
    Future<bool> coloured(String path) async {
      await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
          body: DiffView(
            path: path,
            hunks: const [
              DiffHunk(oldStart: 1, newStart: 1, lines: ['+def f(): pass']),
            ],
          ),
        ),
      ));
      await t.pump();
      return _span(t, 'def')?.style?.fontWeight == FontWeight.w600;
    }

    expect(await coloured('/ws/tool.py'), isTrue);
    expect(await coloured('/ws/tool.dart'), isFalse);
  });

  testWidgets('an unregistered extension keeps the default keyword set',
      (t) async {
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: DiffView(
          path: '/ws/notes.txt',
          hunks: const [
            DiffHunk(oldStart: 1, newStart: 1, lines: ['+const x = 1;']),
          ],
        ),
      ),
    ));
    await t.pump();
    expect(_span(t, 'const')?.style?.fontWeight, FontWeight.w600);
  });

  testWidgets('a long line wraps instead of running off the card', (t) async {
    const long =
        '+    items.add(DiffRowItem(content: lines[i], number: i + 1, kind: kind));';
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Padding(
          padding: const EdgeInsets.all(12),
          child: SizedBox(
            width: 366,
            child: DiffView(
              path: '/ws/a.dart',
              hunks: const [
                DiffHunk(oldStart: 1, newStart: 1, lines: [long]),
              ],
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    final row = find.textContaining('items.add(DiffRowItem');
    expect(row, findsOneWidget);
    // Laid out inside the card, not wider than it.
    expect(t.getSize(row).width, lessThanOrEqualTo(366));
    // And it took more than one line's height to say it.
    expect(t.getSize(row).height, greaterThan(11.5 * 1.625 * 1.5));
  });

  testWidgets('a tall diff stays inside the cap and scrolls vertically',
      (t) async {
    const long =
        '+    items.add(DiffRowItem(content: lines[i], number: i + 1, kind: kind));';
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Padding(
          padding: const EdgeInsets.all(12),
          child: SizedBox(
            width: 366,
            child: DiffView(
              path: '/ws/a.dart',
              hunks: [
                DiffHunk(oldStart: 1, newStart: 1, lines: [
                  for (var i = 0; i < 40; i++) '$long $i',
                ]),
              ],
            ),
          ),
        ),
      ),
    ));
    await t.pump();
    expect(t.getSize(find.byType(DiffView)).height,
        inInclusiveRange(DiffView.maxHeight, DiffView.maxHeight + 4));
    // The far end of the diff is not on screen at rest...
    final last = find.textContaining('kind: kind)); 39');
    expect(last, findsNothing);
    // ...and the body scrolls inside the cap to reach it.
    for (var i = 0; i < 12; i++) {
      await t.drag(find.byType(DiffView), const Offset(0, -120));
      await t.pump();
    }
    expect(last, findsOneWidget);
  });

  for (final arabic in [false, true]) {
    testWidgets('highlighted diff golden ${arabic ? 'ar' : 'en'}', (t) async {
      await t.binding.setSurfaceSize(const Size(390, 320));
      addTearDown(() => t.binding.setSurfaceSize(null));
      await t.pumpWidget(_card(arabic: arabic));
      // The card arrives closed; open it, because the diff body it draws is
      // what this golden exists to show.
      await t.tap(find.byType(InkWell).first);
      // Settle the open animation and the tap's ink splash: either would put a
      // tint on the frame that has nothing to do with the highlighting.
      await t.pumpAndSettle();
      await expectLater(
        find.byType(Scaffold),
        matchesGoldenFile(
            'goldens/diff_highlight_${arabic ? 'ar' : 'en'}_390.png'),
      );
    });
  }
}
