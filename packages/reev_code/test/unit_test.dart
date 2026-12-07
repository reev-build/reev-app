import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_code/reev_code.dart';

TextEditingValue v(String t, [int? caret]) => TextEditingValue(
  text: t,
  selection: TextSelection.collapsed(offset: caret ?? t.length),
);

void main() {
  _languageSets();
  hubTests();
  hubChannelTests();
  bidiTests();
  group('find', () {
    test('plain, case, whole word', () {
      const t = 'Foo foo food';
      expect(findMatches(t, const CodeFindOptions(query: 'foo')).length, 3);
      expect(
        findMatches(
          t,
          const CodeFindOptions(query: 'foo', caseSensitive: true),
        ).length,
        2,
      );
      expect(
        findMatches(
          t,
          const CodeFindOptions(query: 'foo', wholeWord: true),
        ).length,
        2,
      );
    });
    test('regex and invalid regex', () {
      const o = CodeFindOptions(query: r'\d+', regex: true);
      expect(findMatches('a1 b22', o).length, 2);
      const bad = CodeFindOptions(query: '(', regex: true);
      expect(bad.invalidRegex, isTrue);
      expect(findMatches('(', bad), isEmpty);
    });
    test('replace all with group refs', () {
      const o = CodeFindOptions(query: r'(\w+)=(\w+)', regex: true);
      final r = replaceAllMatches('a=b c=d', o, r'$2=$1');
      expect(r.text, 'b=a d=c');
      expect(r.count, 2);
    });
    test('replace one keeps others', () {
      const o = CodeFindOptions(query: 'x');
      final r = replaceMatchAt('x x x', o, 'y', 1);
      expect(r.text, 'x y x');
    });
    test('arabic text is findable', () {
      expect(
        findMatches(
          'مرحبا بالعالم مرحبا',
          const CodeFindOptions(query: 'مرحبا'),
        ).length,
        2,
      );
    });
  });

  group('formatter', () {
    const f = CodeEditingFormatter();
    test('auto-close bracket places caret between', () {
      final r = f.formatEditUpdate(v('foo'), v('foo(', 4));
      expect(r.text, 'foo()');
      expect(r.selection.baseOffset, 4);
    });
    test('type-over closer', () {
      final r = f.formatEditUpdate(v('()', 1), v('())', 2));
      expect(r.text, '()');
      expect(r.selection.baseOffset, 2);
    });
    test('enter keeps indent', () {
      final r = f.formatEditUpdate(v('  a'), v('  a\n', 4));
      expect(r.text, '  a\n  ');
    });
    test('enter between braces opens a block', () {
      final r = f.formatEditUpdate(v('{}', 1), v('{\n}', 2));
      expect(r.text.contains('\n  \n}'), isTrue);
    });
    test('does not auto-close apostrophe inside a word', () {
      final r = f.formatEditUpdate(v('don'), v("don'", 4));
      expect(r.text, "don'");
    });
  });

  group('controller', () {
    test('undo and redo', () {
      final c = CodeEditorController(text: 'a');
      c.value = v('ab');
      c.record();
      c.value = v('abc');
      c.record();
      expect(c.canUndo, isTrue);
      c.undo();
      expect(c.text, 'ab');
      c.undo();
      expect(c.text, 'a');
      expect(c.canUndo, isFalse);
      c.redo();
      expect(c.text, 'ab');
      c.value = v('abx');
      c.record();
      expect(c.canRedo, isFalse);
    });
    test('symbols insert pairs and tab', () {
      final c = CodeEditorController(text: '');
      c.apply(CodeSymbol.paren);
      expect(c.text, '()');
      expect(c.selection.baseOffset, 1);
      c.apply(CodeSymbol.tab);
      expect(c.text, '(  )');
    });
    test('arrow keys move caret', () {
      final c = CodeEditorController(text: 'ab\ncd');
      c.selection = const TextSelection.collapsed(offset: 4);
      c.apply(CodeSymbol.left);
      expect(c.selection.baseOffset, 3);
      c.apply(CodeSymbol.up);
      expect(c.selection.baseOffset, 0);
      c.apply(CodeSymbol.right);
      expect(c.selection.baseOffset, 1);
    });
  });

  test('keyword highlighter marks keyword, string, comment', () async {
    final h = KeywordHighlighter(['final x = "a"; // c']);
    final s = (await h.spans('a.dart', 0, 1)).first;
    final kinds = s.map((e) => e.kind).toSet();
    expect(
      kinds,
      containsAll([
        CodeTokenKind.keyword,
        CodeTokenKind.string,
        CodeTokenKind.comment,
      ]),
    );
  });

  test('strings have en and ar for every key', () {
    const en = CodeStrings(false), ar = CodeStrings(true);
    for (final k in [
      'find',
      'approve',
      'hunk',
      'unchanged',
      'changed',
      'undo',
    ]) {
      expect(ar.t(k), isNot(en.t(k)));
    }
  });
}

void hubTests() {
  test('every real class maps, none fall to plain except unknown', () {
    for (final c in hubClasses) {
      expect(tokenKindForHubClass(c), isNot(CodeTokenKind.plain), reason: c);
    }
    expect(HubSpan.fromIndex(0, 0, 1, 19).cls, 'string');
    expect(HubSpan.fromIndex(0, 0, 1, 99).cls, 'unknown');
  });
  test('hub spans group per line, sorted, overlaps dropped', () {
    final r = spansFromHub(
      const [
        HubSpan(5, 4, 8, 'keyword'),
        HubSpan(5, 0, 3, 'comment'),
        HubSpan(5, 6, 9, 'string'),
        HubSpan(7, 0, 2, 'function.method'),
        HubSpan(9, 0, 1, 'x'),
      ],
      5,
      8,
    );
    expect(r.length, 3);
    expect(r[0].map((e) => e.kind), [
      CodeTokenKind.comment,
      CodeTokenKind.keyword,
    ]);
    expect(r[2].single.kind, CodeTokenKind.function);
  });
}

void bidiTests() {
  test('isolateRtlRuns wraps arabic runs only', () {
    const s = 'x = "نص 7"; // سطر 7';
    final r = isolateRtlRuns(s);
    expect(r, 'x = "\u2067نص 7\u2069"; // \u2067سطر 7\u2069');
    expect(isolateRtlRuns('plain 123'), 'plain 123');
  });
}

void hubChannelTests() {
  test(
    'HubHighlighter maps class indexes through the returned table',
    () async {
      final h = HubHighlighter(
        (p, a, b) async => const HubHighlightResponse(
          classes: ['comment', 'keyword'],
          spans: [(1, 0, 2, 1), (1, 3, 5, 0), (2, 0, 1, 9)],
        ),
      );
      final r = await h.spans('a.rs', 1, 3);
      expect(r[0].map((e) => e.kind), [
        CodeTokenKind.keyword,
        CodeTokenKind.comment,
      ]);
      expect(r[1].single.kind, CodeTokenKind.plain);
    },
  );
}

void _languageSets() {
  group('KeywordHighlighter language sets', () {
    test('a named language colours its own keywords', () {
      final py = KeywordHighlighter(['def f(): pass'], language: 'python');
      expect(py.keywords.contains('def'), isTrue);
      expect(py.keywords.contains('final'), isFalse);
      expect(py.highlightLine('def f(): pass').map((s) => s.kind), contains(CodeTokenKind.keyword));
    });

    test('no language keeps the default set, so old callers are unchanged', () {
      final d = KeywordHighlighter(['final x = 1;']);
      expect(d.keywords, KeywordHighlighter(['x']).keywords);
      expect(d.keywords.contains('final'), isTrue);
      expect(KeywordHighlighter(['x'], keywords: const {'only'}).keywords, const {'only'});
    });

    test('an unknown language falls back to the default set', () {
      expect(KeywordHighlighter(['x'], language: 'cobol').keywords.contains('final'), isTrue);
    });

    test('the language comes from the path extension', () {
      expect(KeywordHighlighter.languageForPath('lib/src/main.dart'), 'dart');
      expect(KeywordHighlighter.languageForPath('/ws/a/b.tsx'), 'typescript');
      expect(KeywordHighlighter.languageForPath('Cargo.rs'), 'rust');
      expect(KeywordHighlighter.languageForPath('conf/app.YAML'), 'yaml');
      expect(KeywordHighlighter.languageForPath('README'), isNull);
      expect(KeywordHighlighter.languageForPath('a.'), isNull);
      expect(KeywordHighlighter.languageForPath(null), isNull);
      expect(KeywordHighlighter.keywordsFor('python'), isNotNull);
      expect(KeywordHighlighter.keywordsFor('cobol'), isNull);
    });

    test('every mapped extension resolves to a keyword set', () {
      for (final ext in ['dart', 'ts', 'tsx', 'js', 'jsx', 'py', 'rs', 'go', 'json', 'yaml', 'yml', 'sql']) {
        final lang = KeywordHighlighter.languageForPath('x.$ext');
        expect(lang, isNotNull, reason: ext);
        expect(KeywordHighlighter.keywordsFor(lang), isNotNull, reason: ext);
      }
    });
  });
}
