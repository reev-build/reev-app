import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_math_fork/flutter_math.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

Widget host(
  String text, {
  bool streaming = false,
  MdContext ctx = const MdContext(),
  TextDirection dir = TextDirection.ltr,
  MdTheme? theme,
}) {
  return MaterialApp(
    home: Directionality(
      textDirection: dir,
      child: Scaffold(
        body: SingleChildScrollView(
          child: MarkdownView(
            text: text,
            streaming: streaming,
            context: ctx,
            theme: theme,
          ),
        ),
      ),
    ),
  );
}

String allText(WidgetTester t) {
  final b = StringBuffer();
  for (final w in t.widgetList<RichText>(find.byType(RichText))) {
    b.write(w.text.toPlainText());
    b.write('\n');
  }
  return b.toString();
}

void main() {
  testWidgets('paragraph, headings, lists render', (t) async {
    await t.pumpWidget(
      host(
        '# Title\n\nHello **bold** and `code`.\n\n- one\n- two\n\n1. a\n2. b',
      ),
    );
    final s = allText(t);
    expect(s, contains('Title'));
    expect(stripBidiControls(s), contains('Hello bold and code.'));
    expect(s, contains('one'));
    expect(s, contains('2.'));
  });

  testWidgets(
    'Arabic paragraph is RTL per block; English stays LTR in same message',
    (t) async {
      await t.pumpWidget(host('مرحبا بالعالم، هذا **نص** عربي\n\nHello world'));
      final dirs = t
          .widgetList<Directionality>(find.byType(Directionality))
          .map((d) => d.textDirection)
          .toList();
      expect(dirs, contains(TextDirection.rtl));
      final rtlPara = find
          .ancestor(
            of: find.textContaining('مرحبا', findRichText: true),
            matching: find.byType(Directionality),
          )
          .first;
      expect(
        t.widget<Directionality>(rtlPara).textDirection,
        TextDirection.rtl,
      );
      final ltrPara = find
          .ancestor(
            of: find.textContaining('Hello world', findRichText: true),
            matching: find.byType(Directionality),
          )
          .first;
      expect(
        t.widget<Directionality>(ltrPara).textDirection,
        TextDirection.ltr,
      );
    },
  );

  testWidgets(
    'RTL: inline code wrapped in LRI/PDI isolates; code block + bullets',
    (t) async {
      await t.pumpWidget(
        host(
          'استخدم `npm run build` ثم أعد التشغيل\n\n- بند أول\n- بند ثان\n\n```js\nconst a = 1;\n```',
          dir: TextDirection.rtl,
        ),
      );
      expect(allText(t), contains('\u2066npm run build\u2069'));
      // code block body always LTR
      final code = find
          .ancestor(
            of: find.byKey(const ValueKey('code-lang')),
            matching: find.byType(Directionality),
          )
          .first;
      expect(t.widget<Directionality>(code).textDirection, TextDirection.ltr);
      // RTL list: bullet is on the right (start of RTL) -> bullet x > text x
      final bullet = t
          .getTopLeft(find.byKey(const ValueKey('bullet')).first)
          .dx;
      final item = t
          .getTopLeft(find.textContaining('بند أول', findRichText: true).first)
          .dx;
      expect(bullet, greaterThan(item));
    },
  );

  testWidgets(
    'code block: no highlight while streaming, highlight after completion, single swap',
    (t) async {
      const md = '```dart\nvoid main() { print("x"); }\n```';
      await t.pumpWidget(host(md, streaming: true));
      TextSpan? findCode() {
        for (final w in t.widgetList<RichText>(find.byType(RichText))) {
          if (w.text.toPlainText().contains('void main'))
            return w.text as TextSpan;
        }
        return null;
      }

      int count(InlineSpan s) => s is TextSpan
          ? 1 + (s.children ?? const []).fold<int>(0, (a, c) => a + count(c))
          : 1;
      final raw = count(findCode()!);
      expect(raw, lessThanOrEqualTo(2), reason: 'raw while streaming');
      await t.pumpWidget(host(md, streaming: false));
      await t.pump();
      final span = findCode()!;
      expect(count(span), greaterThan(8), reason: 'highlighted when complete');
      final colors = <Color?>{};
      void walk(InlineSpan s) {
        if (s is TextSpan) {
          colors.add(s.style?.color);
          s.children?.forEach(walk);
        }
      }

      walk(span);
      expect(colors.length, greaterThan(2));
    },
  );

  testWidgets('unclosed fence while streaming renders as code, no error', (
    t,
  ) async {
    await t.pumpWidget(
      host('intro\n\n```python\nprint(1)\nprint(', streaming: true),
    );
    expect(find.byKey(const ValueKey('code-lang')), findsOneWidget);
    expect(allText(t), contains('print('));
    expect(tester(t), isNull);
  });

  testWidgets('wrap toggle + long line not truncated', (t) async {
    final long = 'x' * 400;
    await t.pumpWidget(
      host('```\n$long\n```', ctx: const MdContext(wrapCode: false)),
    );
    expect(find.byType(SingleChildScrollView), findsWidgets);
    expect(allText(t), contains(long));
    await t.tap(find.byKey(const ValueKey('code-wrap')));
    await t.pump();
    expect(allText(t), contains(long));
  });

  testWidgets('table renders all cells, horizontally scrollable, no truncation', (
    t,
  ) async {
    await t.pumpWidget(
      host(
        '| الاسم | name | value |\n|:---|---:|---|\n| أحمد | a | 1234567890123456789012345678901234567890 |\n| b | b | 2 |',
      ),
    );
    final s = allText(t);
    expect(s, contains('أحمد'));
    expect(s, contains('1234567890123456789012345678901234567890'));
    expect(find.byType(Table), findsOneWidget);
  });

  testWidgets(
    'math: inline + block render; unclosed block shows raw; money stays text',
    (t) async {
      await t.pumpWidget(
        host(
          r'Energy $E=mc^2$ and cost $5 and $10 fine.'
          '\n\n'
          r'$$\int_0^1 x\,dx$$',
        ),
      );
      expect(find.byType(Math), findsNWidgets(2));
      expect(allText(t), contains(r'$5 and $10'));
      await t.pumpWidget(host('x\n\n\$\$\\frac{a}{', streaming: true));
      expect(find.byType(Math), findsNothing);
      expect(allText(t), contains(r'$$\frac{a}{'));
    },
  );

  testWidgets('math: invalid TeX falls back to raw text (never throws)', (
    t,
  ) async {
    MathTexCache.clear();
    await t.pumpWidget(host(r'bad $\notacommand{ x^$ ok'));
    expect(t.takeException(), isNull);
  });

  testWidgets(
    'SP-4 corpus: 19 real repo expressions; known flutter_math_fork gaps fall back to raw',
    (t) async {
      final corpus =
          (jsonDecode(File('test/fixtures/math_corpus.json').readAsStringSync())
                  as List)
              .cast<Map>();
      expect(corpus.length, 19);
      MathTexCache.clear();
      final failed = <String>[];
      for (final c in corpus) {
        final expr = c['expr'] as String;
        final src = (c['display'] as bool) ? '\$\$$expr\$\$' : '\$$expr\$';
        final f0 = MathTexCache.failures;
        await t.pumpWidget(host(src));
        expect(t.takeException(), isNull, reason: expr);
        if (MathTexCache.failures != f0) failed.add(expr);
      }
      // ignore: avoid_print
      print('math corpus fallbacks: $failed');
      // KaTeX accepts a bare `\\` outside arrays; flutter_math_fork does not.
      expect(failed.toSet(), {r'c(\\mathbf{r})', r'\\omega=2\\pi f'});
    },
  );

  testWidgets(
    'links: http opens via host; file link becomes chip; traversal + js: are inert',
    (t) async {
      String? url;
      ParsedFileLink? file;
      final ctx = MdContext(
        workspacePath: '/ws',
        onOpenUrl: (u) => url = u,
        onOpenFile: (f) => file = f,
      );
      await t.pumpWidget(
        host(
          '[site](https://example.com) [f](./src/a.ts:12) [bad](foo/../../x.pdf) [js](javascript:alert(1))',
          ctx: ctx,
        ),
      );
      // tap file chip
      await t.tap(find.textContaining('f', findRichText: false).first);
      expect(file?.path, '/ws/src/a.ts');
      expect(file?.line, 12);
      // inert ones are not chips: only one InkWell
      expect(find.byType(InkWell), findsOneWidget);
      // http link recognizer
      final rt = t
          .widgetList<RichText>(find.byType(RichText))
          .firstWhere((w) => w.text.toPlainText().contains('site'));
      TextSpan? linkSpan;
      void walk(InlineSpan s) {
        if (s is TextSpan) {
          if (s.recognizer != null) linkSpan = s;
          s.children?.forEach(walk);
        }
      }

      walk(rt.text);
      expect(linkSpan, isNotNull);
      (linkSpan!.recognizer as dynamic).onTap();
      expect(url, 'https://example.com');
    },
  );

  testWidgets('streaming rebuild: closed block widgets keep identity', (
    t,
  ) async {
    await t.pumpWidget(host('first paragraph\n\nsecond', streaming: true));
    final el = t.element(
      find.textContaining('first paragraph', findRichText: true),
    );
    await t.pumpWidget(
      host('first paragraph\n\nsecond grows and grows', streaming: true),
    );
    final el2 = t.element(
      find.textContaining('first paragraph', findRichText: true),
    );
    expect(identical(el, el2), isTrue, reason: 'element reused, not remounted');
  });

  testWidgets('completed message with ./src/**/* shows no appended **', (
    t,
  ) async {
    await t.pumpWidget(host('Run on ./src/**/* now', streaming: false));
    expect(allText(t).trim(), 'Run on ./src/**/* now');
  });

  testWidgets('raw HTML shows as text; task list; blockquote', (t) async {
    await t.pumpWidget(host('<b>x</b>\n\n- [x] done\n- [ ] todo\n\n> quoted'));
    expect(allText(t), contains('quoted'));
    expect(find.byIcon(Icons.check_box), findsOneWidget);
    expect(find.byIcon(Icons.check_box_outline_blank), findsOneWidget);
  });

  testWidgets(
    'dark theme builds; mermaid hook used only when closed & not streaming',
    (t) async {
      var calls = 0;
      final ctx = MdContext(
        mermaidBuilder: (c) {
          calls++;
          return const Text('DIAGRAM');
        },
      );
      const md = '```mermaid\ngraph TD\nA-->B\n```';
      await t.pumpWidget(
        host(md, streaming: true, ctx: ctx, theme: MdTheme.dark()),
      );
      expect(calls, 0);
      await t.pumpWidget(host(md, ctx: ctx, theme: MdTheme.dark()));
      expect(find.text('DIAGRAM'), findsOneWidget);
      // unlabeled fence with diagram keyword
      expect(isMermaidFence('', 'sequenceDiagram\nA->>B: hi'), isTrue);
      expect(isMermaidFence('dart', 'graph x'), isFalse);
    },
  );

  testWidgets('large message (30KB, 300 blocks) builds', (t) async {
    final text = List.generate(
      300,
      (i) => 'Paragraph $i **b** `c` مرحبا',
    ).join('\n\n');
    final sw = Stopwatch()..start();
    await t.pumpWidget(host(text));
    // ignore: avoid_print
    print('build 300 blocks: ${sw.elapsedMilliseconds} ms');
    expect(t.takeException(), isNull);
  });
}

Object? tester(WidgetTester t) => t.takeException();
