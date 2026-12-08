import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_markdown/reev_markdown.dart';

// The code block header shows the language's glyph and the language name
// lowercased. The reference puts a file-type icon before the label and
// lowercases the label (code-block.tsx:202, :205); it derives the icon from a
// filename it also displays, which we do not draw, so ours is one step:
// language -> icon (see code_lang_icon.dart for the reasoning and the gap).

Widget _host(String text) => MaterialApp(
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
          body: SingleChildScrollView(child: MarkdownView(text: text)),
        ),
      ),
    );

void main() {
  test('language to icon, with a default for anything unknown', () {
    expect(reevCodeLangIcon('dart'), Icons.flutter_dash);
    expect(reevCodeLangIcon('Dart'), Icons.flutter_dash);
    expect(reevCodeLangIcon('ts'), Icons.javascript);
    expect(reevCodeLangIcon('TypeScript'), Icons.javascript);
    expect(reevCodeLangIcon('bash'), Icons.terminal);
    expect(reevCodeLangIcon('json'), Icons.data_object);
    expect(reevCodeLangIcon('markdown'), Icons.description_outlined);
    expect(reevCodeLangIcon(''), Icons.code);
    expect(reevCodeLangIcon('brainfuck'), Icons.code);
  });

  testWidgets('the header shows the icon and a lowercase label', (t) async {
    await t.pumpWidget(_host('```Dart\nvoid main() {}\n```'));
    await t.pumpAndSettle();

    expect(find.byIcon(Icons.flutter_dash), findsOneWidget);
    final label = t.widget<Text>(find.byKey(const ValueKey('code-lang')));
    expect(label.data, 'dart');
  });

  testWidgets('an untagged fence reads as text with the default glyph',
      (t) async {
    await t.pumpWidget(_host('```\nplain\n```'));
    await t.pumpAndSettle();

    expect(find.byIcon(Icons.code), findsOneWidget);
    final label = t.widget<Text>(find.byKey(const ValueKey('code-lang')));
    expect(label.data, 'text');
  });
}
