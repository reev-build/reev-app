import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_markdown/reev_markdown.dart';

const _doc = r'''# عنوان — Heading

مرحبا بالعالم، هذا **نص عريض** مع `npm run build` وملف [app.ts](./src/app.ts:12).

Plain paragraph with **bold**, `inline code` and a [link](https://example.com).

- بند أول
- item two
1. one
2. two

| الاسم | Name |
|---|---|
| أحمد | a |

```dart
void main() => print("hi"); // تعليق
```
''';

void main() {
  testWidgets(
    'MarkdownView picks up dark Reev theme with no explicit MdTheme',
    (t) async {
      await t.pumpWidget(
        MaterialApp(
          theme: ReevTheme.zaiDark(),
          home: const Scaffold(body: MarkdownView(text: 'plain')),
        ),
      );
      final text = t.widget<RichText>(find.text('plain', findRichText: true));
      final colors = <Color?>[];
      final sizes = <double?>[];
      void walk(InlineSpan s) {
        if (s is TextSpan) {
          colors.add(s.style?.color);
          sizes.add(s.style?.fontSize);
          s.children?.forEach(walk);
        }
      }

      walk(text.text);
      expect(colors, contains(MdTheme.dark().text));
      expect(sizes, contains(13));
    },
  );

  for (final w in [390.0, 412.0, 430.0]) {
    for (final dark in [false, true]) {
      for (final rtl in [false, true]) {
        testWidgets(
          'reev theme golden ${w.toInt()} ${dark ? 'dark' : 'light'} ${rtl ? 'rtl' : 'ltr'}',
          (t) async {
            t.view.physicalSize = Size(w * 2, 900 * 2);
            t.view.devicePixelRatio = 2;
            addTearDown(t.view.reset);
            await t.pumpWidget(
              MaterialApp(
                debugShowCheckedModeBanner: false,
                theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
                home: Directionality(
                  textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
                  child: Scaffold(
                    body: SingleChildScrollView(
                      padding: const EdgeInsets.all(12),
                      child: MarkdownView(
                        text: _doc,
                        context: const MdContext(workspacePath: '/ws'),
                      ),
                    ),
                  ),
                ),
              ),
            );
            await t.pump();
            await expectLater(
              find.byType(MaterialApp),
              matchesGoldenFile(
                'goldens/reev_${w.toInt()}_${dark ? 'dark' : 'light'}_${rtl ? 'rtl' : 'ltr'}.png',
              ),
            );
          },
        );
      }
    }
  }
}
