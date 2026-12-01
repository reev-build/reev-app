import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:markdown/markdown.dart' as md;

String textOf(List<MdBlock> bs) => bs
    .expand((b) => b.nodes)
    .map((n) => n is md.Element ? n.textContent : (n as md.Text).text)
    .join('|');

void main() {
  group('prod-bug fixtures (repo: message.tsx comments)', () {
    final fx =
        jsonDecode(File('test/fixtures/prod_bugs.json').readAsStringSync())
            as Map;

    test('BUG 1: remend appended ** to ./src/**/* on a FINISHED message', () {
      final text = fx['bug_glob_bold']['text'] as String;
      final e = MdEngine();
      final done = e.update(text, streaming: false);
      final plain = textOf(done);
      expect(plain, contains('./src/**/*'));
      // exactly the original 3 occurrences of the glob, no appended '**'
      expect(
        RegExp(r'\*\*').allMatches(plain).length,
        'x'.allMatches('x').length * 0 +
            RegExp(
              r'\*\*',
            ).allMatches(text.replaceAll('**done**', 'done')).length,
      );
      expect(plain.endsWith('**'), isFalse);
      // while streaming, the repair must not treat the glob as an opener either
      final s = MdEngine().update('Use ./src/**/*', streaming: true);
      expect(textOf(s), 'Use ./src/**/*');
      expect(repairIncomplete('Use ./src/**/*'), 'Use ./src/**/*');
      // a REAL unclosed bold is still repaired on the streaming tail
      expect(repairIncomplete('hello **wor'), 'hello **wor**');
    });

    test(
      'BUG 2 (#185): completed/history never uses streaming mode; one static parse; stable under remount',
      () {
        final long = List.generate(
          300,
          (i) => 'Paragraph $i with `code` and **bold** ./src/**/*',
        ).join('\n\n');
        // history: mounted over and over (virtual scroll remounts) -> same result, no repair, parses once each mount
        for (var i = 0; i < 25; i++) {
          final e = MdEngine();
          final b = e.update(long, streaming: false);
          expect(b.length, 300);
          expect(b.every((x) => !x.open), isTrue);
          expect(e.fullParses, 0);
        }
        // live stream -> complete: exactly ONE full static re-parse, tail no longer open
        final e = MdEngine();
        e.update('abc **x', streaming: true);
        expect(e.blocks.last.open, isTrue);
        final done = e.update('abc **x', streaming: false);
        expect(e.fullParses, 1);
        expect(done.last.open, isFalse);
        // idempotent: updating again with the same static text reparses nothing
        final before = e.reparsedBlocks;
        e.update('abc **x', streaming: false);
        expect(e.reparsedBlocks, before);
      },
    );
  });

  group('pre-pass (ports of message.tsx)', () {
    test('money / env vars are escaped, real math kept', () {
      expect(
        normalizeSingleDollarMath(r'I paid $5 and $10 total'),
        r'I paid \$5 and $10 total',
      );
      expect(
        normalizeSingleDollarMath(r'set $HOME and $PATH'),
        r'set \$HOME and $PATH',
      );
      // parity quirk (same as web heuristic): '/' inside makes it look like math
      expect(normalizeSingleDollarMath(r'$HOME/bin:$PATH'), r'$HOME/bin:$PATH');
      expect(
        normalizeSingleDollarMath(r'range $5-$10 ok'),
        r'range \$5-$10 ok',
      );
      expect(
        normalizeSingleDollarMath(r'let $x^2 + y^2$ be'),
        r'let $x^2 + y^2$ be',
      );
      expect(normalizeSingleDollarMath(r'$\alpha$'), r'$\alpha$');
      expect(normalizeSingleDollarMath(r'$x$'), r'$x$');
    });
    test('code is untouched', () {
      expect(normalizeSingleDollarMath(r'`$5 and $10`'), r'`$5 and $10`');
      expect(
        normalizeSingleDollarMath('```\necho \$HOME \$PATH\n```\n\$a \$b'),
        '```\necho \$HOME \$PATH\n```\n\\\$a \$b',
      );
    });
  });

  group('block splitter', () {
    test(
      'fences: ~~~, longer fences, nested shorter fence stays inside, unclosed',
      () {
        final b = splitBlocks('a\n\n````\n```\ninner\n```\n````\n\nz');
        expect(b.map((x) => x.kind), [
          BlockKind.paragraph,
          BlockKind.fence,
          BlockKind.paragraph,
        ]);
        expect(b[1].src, '```\ninner\n```');
        final u = splitBlocks('intro\n```dart\nvoid main() {');
        expect(u.last.kind, BlockKind.fence);
        expect(u.last.closed, isFalse);
        expect(u.last.fenceLang, 'dart');
        expect(splitBlocks('~~~\nx\n~~~').single.closed, isTrue);
      },
    );
    test(
      'list across blank lines stays one block; heading splits without blank',
      () {
        expect(splitBlocks('- a\n\n- b\n- c').length, 1);
        final h = splitBlocks('text\n# Title\nmore');
        expect(h.map((x) => x.kind), [
          BlockKind.paragraph,
          BlockKind.heading,
          BlockKind.paragraph,
        ]);
      },
    );
    test('math blocks', () {
      final b = splitBlocks('\$\$\nE=mc^2\n\$\$\n\nafter');
      expect(b.first.kind, BlockKind.math);
      expect(b.first.src, 'E=mc^2');
      expect(b.first.closed, isTrue);
      expect(splitBlocks('\$\$\nE=mc').single.closed, isFalse);
      expect(splitBlocks(r'$$x+y$$').single.src, 'x+y');
    });
    test('table detection', () {
      expect(
        splitBlocks('| a | b |\n|---|---|\n| 1 | 2 |').single.kind,
        BlockKind.table,
      );
    });
  });

  group('incremental engine', () {
    test('closed blocks are never reparsed on later deltas', () {
      final text = List.generate(
        40,
        (i) => 'Block number $i with some text.',
      ).join('\n\n');
      final e = MdEngine();
      for (var i = 5; i <= text.length; i += 5) {
        e.update(text.substring(0, i), streaming: true);
      }
      final chunks = (text.length / 5).ceil();
      // naive reparse-everything would be ~chunks*20 on average; we reparse ~1 tail + 1 per closing
      expect(e.reparsedBlocks, lessThan(chunks * 2 + 60));
      expect(e.blocks.length, 40);
    });

    test('ids stay stable for closed blocks while tail grows', () {
      final e = MdEngine();
      e.update('first\n\nsecond par', streaming: true);
      final id0 = e.blocks[0].id;
      e.update('first\n\nsecond paragraph grows\n\nthird', streaming: true);
      expect(e.blocks[0].id, id0);
      expect(
        identical(
          e.blocks[0],
          e.update(
            'first\n\nsecond paragraph grows\n\nthird!',
            streaming: true,
          )[0],
        ),
        isTrue,
      );
    });

    test('30KB streamed in 5-char chunks: per-delta engine time budget', () {
      final para =
          'Lorem **ipsum** dolor `sit` amet, ملاحظة عربية هنا consectetur [link](https://x.y) elit.\n\n';
      final text = List.filled(
        30000 ~/ para.length + 1,
        para,
      ).join().substring(0, 30000);
      final e = MdEngine();
      final sw = Stopwatch()..start();
      var worst = 0;
      for (var i = 5; i <= text.length; i += 5) {
        final t0 = sw.elapsedMicroseconds;
        e.update(text.substring(0, i), streaming: true);
        final d = sw.elapsedMicroseconds - t0;
        if (d > worst) worst = d;
      }
      final avgMs = sw.elapsedMicroseconds / (text.length / 5) / 1000;
      // ignore: avoid_print
      print(
        'engine 30KB/5ch: avg ${avgMs.toStringAsFixed(2)} ms/delta, worst ${(worst / 1000).toStringAsFixed(1)} ms',
      );
      expect(avgMs, lessThan(8));
    });
  });

  group('repair (streaming tail)', () {
    test('cases', () {
      expect(repairIncomplete('a *it'), 'a *it*');
      expect(repairIncomplete('a ~~gone'), 'a ~~gone~~');
      expect(repairIncomplete('a `cod'), 'a `cod`');
      expect(repairIncomplete('a [t](http://x'), 'a [t](http://x)');
      expect(repairIncomplete('dangling **'), 'dangling ');
      expect(
        repairIncomplete('snake_case_name and 2*3'),
        'snake_case_name and 2*3',
      );
      expect(repairIncomplete('keep **a** done'), 'keep **a** done');
      expect(repairIncomplete(r'esc \*not'), r'esc \*not');
      expect(repairIncomplete('مرحبا **بالعا'), 'مرحبا **بالعا**');
    });
    test('partial table row dropped until newline', () {
      final e = MdEngine();
      final b = e.update(
        '| a | b |\n|---|---|\n| 1 | 2 |\n| 3 |',
        streaming: true,
      );
      expect(b.single.kind, BlockKind.table);
      expect(textOf(b), isNot(contains('3')));
    });
    test('Arabic + bold + Arabic punctuation parses as strong', () {
      final b = MdEngine().update(
        'مرحبا **بالعالم**، كيف حالك؟ و«**نص**»',
        streaming: false,
      );
      final p = b.single.nodes.single as md.Element;
      expect(
        p.children!
            .whereType<md.Element>()
            .where((x) => x.tag == 'strong')
            .length,
        2,
      );
    });
    test('single tilde is literal, double tilde is strike', () {
      final b = MdEngine().update('~5 items and ~~gone~~', streaming: false);
      final p = b.single.nodes.single as md.Element;
      expect(p.children!.whereType<md.Element>().map((e) => e.tag), ['del']);
      expect((p.children!.first as md.Text).text, contains('~5'));
    });
    test('raw HTML is text, not elements', () {
      final b = MdEngine().update(
        '<script>alert(1)</script> hi',
        streaming: false,
      );
      final tags = <String>[];
      void walk(md.Node n) {
        if (n is md.Element) {
          tags.add(n.tag);
          n.children?.forEach(walk);
        }
      }

      b.expand((x) => x.nodes).forEach(walk);
      expect(tags.contains('script'), isFalse);
    });
  });

  group('file links (oracle: markdownFileLink.test.ts)', () {
    ParsedFileLink? r(String? ws, String h, {String? home}) =>
        resolveFileLink(ws, h, homePath: home);
    test('parse', () {
      expect(
        parseFileLinkTarget('/Users/dev/p/src/a.tsx:30:4'),
        const ParsedFileLink('/Users/dev/p/src/a.tsx', 30, 4),
      );
      expect(
        parseFileLinkTarget('./src/app.ts'),
        const ParsedFileLink('./src/app.ts'),
      );
      expect(
        parseFileLinkTarget('src/main.ts#L12-L80'),
        const ParsedFileLink('src/main.ts', 12),
      );
      for (final h in [
        '“./src/report.pdf:12:3”',
        '‘./src/report.pdf#L12-L80’',
        "'./src/report.pdf'",
      ]) {
        expect(parseFileLinkTarget(h).path, './src/report.pdf');
      }
      expect(
        parseFileLinkTarget('./report%2520final.md:12'),
        const ParsedFileLink('./report%20final.md', 12),
      );
      expect(
        parseFileLinkTarget('file:///workspace/report%2520final.md').path,
        '/workspace/report%20final.md',
      );
      expect(
        parseFileLinkTarget('file:///C:/Users/dev/p/src/app.ts:12:3'),
        const ParsedFileLink('C:/Users/dev/p/src/app.ts', 12, 3),
      );
      expect(stripBalancedPathQuotes('./‘docs/说明.md’'), './docs/说明.md');
      expect(stripBalancedPathQuotes('/“./docs/说明.md”'), './docs/说明.md');
      expect(
        stripBalancedPathQuotes('%E2%80%9C./docs/说明%2520文档.md%E2%80%9D'),
        './docs/说明%2520文档.md',
      );
    });
    test('resolve', () {
      expect(
        r('/workspace', './src/app.ts:12'),
        const ParsedFileLink('/workspace/src/app.ts', 12),
      );
      expect(
        r('/workspace', '“docs/report.pdf”'),
        const ParsedFileLink('/workspace/docs/report.pdf'),
      );
      expect(
        r('/workspace', './‘docs/report.pdf’'),
        const ParsedFileLink('/workspace/docs/report.pdf'),
      );
      expect(
        r('/workspace', '~/Desktop/report.pdf:12', home: '/Users/demo'),
        const ParsedFileLink('/Users/demo/Desktop/report.pdf', 12),
      );
      expect(r('/workspace', '~/Desktop/report.pdf'), isNull);
      expect(
        r('/workspace', '~other/Desktop/report.pdf', home: '/Users/demo'),
        isNull,
      );
      expect(
        r('/workspace', 'src/app/page.tsx'),
        const ParsedFileLink('/workspace/src/app/page.tsx'),
      );
      expect(r('/workspace', 'foo/../../private.pdf'), isNull);
      expect(r('/workspace', '/foo/../../private.pdf'), isNull);
      expect(r('/workspace', 'foo/%2E%2E/%2E%2E/private.pdf'), isNull);
      expect(r(r'C:\workspace', r'dir\..\..\private.pdf'), isNull);
      expect(
        r('/workspace', './a/../report.pdf'),
        const ParsedFileLink('/workspace/report.pdf'),
      );
      expect(
        r(r'C:\workspace', r'dir\draft\..\report.pdf'),
        const ParsedFileLink(r'C:\workspace\dir\report.pdf'),
      );
      expect(
        r('/workspace', 'src/main.ts#L12-L80'),
        const ParsedFileLink('/workspace/src/main.ts', 12),
      );
      expect(
        r('/workspace', '/Users/dev/p/a.tsx:30'),
        const ParsedFileLink('/Users/dev/p/a.tsx', 30),
      );
      expect(
        r('/workspace', '/workspace/report.pdf'),
        const ParsedFileLink('/workspace/report.pdf'),
      );
      expect(
        r('/workspace', 'C:/Users/dev/p/a.tsx:30'),
        const ParsedFileLink('C:/Users/dev/p/a.tsx', 30),
      );
      expect(
        r(r'C:\workspace', '/C:/Users/demo/project/report.md:12:3'),
        const ParsedFileLink('C:/Users/demo/project/report.md', 12, 3),
      );
      expect(
        r(r'\\server\share\repo', '/C:/Users/demo/project/report.md'),
        const ParsedFileLink('C:/Users/demo/project/report.md'),
      );
      expect(r('/workspace', '/C:/Users/demo/project/report.md'), isNull);
      expect(
        r('/workspace', './src/Auto%20Snake/engine.ts:12'),
        const ParsedFileLink('/workspace/src/Auto Snake/engine.ts', 12),
      );
      expect(
        r('/workspace', 'file:///Users/dev/p/G.tsx'),
        const ParsedFileLink('/Users/dev/p/G.tsx'),
      );
      expect(
        r('/workspace', '/flappy.html'),
        const ParsedFileLink('/workspace/flappy.html'),
      );
      expect(r('/workspace', 'https://example.com/docs'), isNull);
    });
  });

  group('bidi', () {
    test('first strong', () {
      expect(firstStrongDirection('مرحبا hello').name, 'rtl');
      expect(firstStrongDirection('hello مرحبا').name, 'ltr');
      expect(firstStrongDirection('123 — مرحبا').name, 'rtl');
      expect(firstStrongDirection('123 ...').name, 'ltr');
    });
  });
}
