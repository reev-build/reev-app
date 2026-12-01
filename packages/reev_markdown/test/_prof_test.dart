import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_markdown/src/engine.dart';

const _blocks = [
  '## عنوان القسم Section title\n\n',
  'فقرة عربية طويلة مع كلمات English مختلطة و `inline code` و **bold** و [link](https://example.com) لاختبار الأداء.\n\n',
  '- عنصر أول\n- item two with `code`\n- عنصر ثالث\n\n',
  '```dart\nvoid main() {\n  for (var i = 0; i < 10; i++) { print(i); }\n}\n```\n\n',
  '| col A | عمود ب |\n|---|---|\n| 1 | ٢ |\n| x | y |\n\n',
  '1. first\n2. second\n3. third\n\n',
];
String doc(int n) =>
    List.generate(n, (i) => _blocks[i % _blocks.length]).join();
void main() {
  testWidgets('prof', (t) async {
    final d = doc(480);
    final sw = Stopwatch()..start();
    final e = MdEngine();
    e.update(d, streaming: false);
    print('PARSE ${sw.elapsedMilliseconds}ms');
    for (var i = 0; i < 2; i++) {
      sw.reset();
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(child: MarkdownView(text: d)),
          ),
        ),
      );
      print('FULL ${sw.elapsedMilliseconds}ms');
      await t.pumpWidget(const SizedBox());
    }
  });
}
