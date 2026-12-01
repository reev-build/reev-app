import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

const d = 'zcode-file-citation';
String proj(String s) => projectCitationsForStreaming(s, streaming: true);

Widget host(String text, {bool streaming = false, MdContext? ctx}) =>
    MaterialApp(
      home: Scaffold(
        body: SingleChildScrollView(
          child: MarkdownView(
            text: text,
            streaming: streaming,
            context:
                ctx ??
                MdContext(
                  renderCitations: true,
                  workspacePath: '/workspace',
                  onOpenFile: (_) {},
                ),
          ),
        ),
      ),
    );

String allText(WidgetTester t) => t
    .widgetList<RichText>(find.byType(RichText))
    .map((w) => w.text.toPlainText())
    .join('\n');

void main() {
  group('extract (ported from zcodeFileCitation.test.ts)', () {
    test('path/purpose/artifact_kind kept, other locators tolerated', () {
      final content = [
        '前文 ::$d{path="docs/年度 报告.docx" purpose="output" artifact_kind="document" page_number=4 future_locator="ignored"} 后文',
        "::$d{path='C:\\Users\\张三\\演示 文稿.pptx', artifact_kind=presentation, slide_number=3}",
        ':$d{path="sheets/年度 总结.xlsx" purpose="source" artifact_kind="workbook" sheet_name="总览"}',
        ':::$d{path="reports/论文.pdf" purpose="source"}',
      ].join('\n');
      final r = extractCitations(content);
      expect(r.length, 4);
      expect(r[0].path, 'docs/年度 报告.docx');
      expect(r[0].purpose, 'output');
      expect(r[0].artifactKind, 'document');
      expect(r[0].start, 3);
      expect(r[0].end, content.indexOf('} 后文') + 1);
      expect(r[1].path, 'C:\\Users\\张三\\演示 文稿.pptx');
      expect(r[1].artifactKind, 'presentation');
      expect(r[1].purpose, isNull);
      expect(r[2].path, 'sheets/年度 总结.xlsx');
      expect(r[2].start, content.indexOf('\n:$d') + 1);
      expect(r[3].path, 'reports/论文.pdf');
      expect(r[3].end, content.length);
    });
    test('smart quotes', () {
      final r = extractCitations(
        '::$d{path=“docs/年度 报告.docx” purpose=‘output’ artifact_kind="document"}\n::$d{path=\'docs/普通 报告.pdf\' purpose="output"}',
      );
      expect(r.map((c) => (c.path, c.purpose, c.artifactKind)).toList(), [
        ('docs/年度 报告.docx', 'output', 'document'),
        ('docs/普通 报告.pdf', 'output', null),
      ]);
    });
    test('unclosed, malformed, missing path, 4 colons ignored', () {
      expect(
        extractCitations(
          [
            '::$d{purpose="output"}',
            '::$d{path "missing equals.pdf"}',
            '::$d{path="unclosed.pdf"',
            ':$d{path "single-colon-missing-equals.pdf"}',
            '::::$d{path="too-many-colons.pdf"}',
          ].join('\n'),
        ),
        isEmpty,
      );
    });
    test('mismatched smart quotes fail closed', () {
      expect(extractCitations('::$d{path=“docs/report.pdf\'}'), isEmpty);
    });
  });

  group('streaming projection', () {
    test('hides unclosed tail, keeps later text', () {
      expect(proj('正文\n::$d{path="reports/result.pdf"'), '正文\n');
      expect(proj('请注意 ::$d{path="reports/result.pdf"'), '请注意 ');
      final m = proj('正文\n::$d{path="reports/result.pdf"\n后续说明仍然可见');
      expect(m, contains('后续说明仍然可见'));
      expect(m, contains('::$d'));
      final im = proj('请注意 ::$d{path="reports/result.pdf" 后续说明');
      expect(im, contains('请注意'));
      expect(im, contains('后续说明'));
      expect(proj('正文\n:$d{path="reports/legacy.pdf"'), '正文\n');
      final lm = proj('正文\n:$d{path="reports/legacy.pdf"\n后续说明仍然可见');
      expect(lm, contains('后续说明仍然可见'));
      expect(lm, contains(':$d'));
      expect(proj('正文\n:::$d{path="reports/triple.pdf"'), '正文\n');
    });
    test('prefix staged until name complete', () {
      expect(proj('正文\n::'), '正文\n');
      expect(proj('正文\n::zcode-file-cit'), '正文\n');
      expect(proj('正文\n:'), '正文\n:');
      expect(proj('正文\n:zcode-file-cit'), '正文\n');
      expect(proj('正文\n:::zcode-file-cit'), '正文\n');
      expect(proj('正文\n::${d}X'), contains('::${d}X'));
      expect(proj('正文\n:${d}X'), contains(':${d}X'));
    });
    test('smart-quote unclosed tail hidden', () {
      expect(proj('正文\n::$d{path=“docs/report.pdf”'), '正文\n');
    });
    test('not streaming: untouched', () {
      const s = '正文\n::$d{path="a.pdf"';
      expect(projectCitationsForStreaming(s, streaming: false), s);
    });
    test('code is protected', () {
      expect(proj('```\n::$d{path="a.pdf"\n```'), contains('::$d'));
      expect(proj('`::$d{path="a.pdf"`'), contains('::$d'));
    });
  });

  group('preview kind', () {
    test('mapping and compatibility', () {
      expect(
        resolveCitationPreviewKind(
          artifactKind: 'document',
          path: 'report.docx',
        ),
        CitationPreviewKind.docx,
      );
      expect(
        resolveCitationPreviewKind(
          artifactKind: 'presentation',
          path: 'deck.pptx',
        ),
        CitationPreviewKind.pptx,
      );
      expect(
        resolveCitationPreviewKind(artifactKind: 'workbook', path: 'book.xlsx'),
        CitationPreviewKind.xlsx,
      );
      expect(
        resolveCitationPreviewKind(path: 'paper.PDF'),
        CitationPreviewKind.pdf,
      );
      expect(resolveCitationPreviewKind(path: 'README.md'), isNull);
      expect(
        resolveCitationPreviewKind(artifactKind: 'document', path: 'paper.pdf'),
        isNull,
      );
      expect(
        resolveCitationPreviewKind(artifactKind: 'unknown', path: 'paper.pdf'),
        isNull,
      );
      expect(
        resolveCitationPreviewKind(artifactKind: '', path: 'paper.pdf'),
        isNull,
      );
    });
  });

  group('rendering (ported from messageResponseStreamdownMode.test.ts)', () {
    test('citationsToLinks: workspace-relative, Windows, out of workspace', () {
      final l = citationsToLinks(
        '::$d{path="docs/年度 报告.pdf" purpose="output"}',
        workspacePath: '/workspace',
      );
      expect(l, contains('[年度 报告.pdf](</workspace/docs/年度 报告.pdf>'));
      final w = citationsToLinks(
        '::$d{path="C:\\Users\\demo\\年度 报告.pdf"}',
        workspacePath: 'C:\\workspace',
      );
      expect(w, contains('C:/Users/demo/年度 报告.pdf'));
      final u = citationsToLinks(
        '::$d{path="file:///C:/Users/demo/report.pdf"}',
        workspacePath: 'C:\\workspace',
      );
      expect(u, contains('C:/Users/demo/report.pdf'));
      const bad = '::$d{path="foo/../../private.pdf"}';
      expect(citationsToLinks(bad, workspacePath: '/workspace'), bad);
    });
    test('smart-quoted path with fullwidth colon prefix', () {
      final l = citationsToLinks(
        '已生成 ：:$d{path=“/workspace/冰岛 行程.pdf” purpose="output"}',
        workspacePath: '/workspace',
      );
      expect(l, contains('</workspace/冰岛 行程.pdf>'));
      expect(l, isNot(contains('“')));
    });
    test('citation in code is not parsed', () {
      const s =
          '`::$d{path="docs/report.pdf"}`\n\n```\n:$d{path="docs/legacy.pdf"}\n```';
      expect(citationsToLinks(s, workspacePath: '/workspace'), s);
    });

    testWidgets('final row: card; streaming: chip; plain filename untouched', (
      t,
    ) async {
      const txt =
          '普通文件 report.pdf。\n\n::$d{path="docs/年度 报告.pdf" purpose="output" page_number=2}';
      await t.pumpWidget(host(txt));
      await t.pump();
      expect(find.byKey(const ValueKey('citation-card')), findsOneWidget);
      expect(allText(t), contains('普通文件 report.pdf'));
      expect(allText(t), isNot(contains(d)));
      await t.pumpWidget(host(txt, streaming: true));
      await t.pump();
      expect(find.byKey(const ValueKey('citation-card')), findsNothing);
      expect(allText(t), contains('年度 报告.pdf'));
    });
    testWidgets('card tap opens resolved file', (t) async {
      ParsedFileLink? got;
      await t.pumpWidget(
        host(
          '::$d{path="a/b.pdf"}',
          ctx: MdContext(
            renderCitations: true,
            workspacePath: '/workspace',
            onOpenFile: (l) => got = l,
          ),
        ),
      );
      await t.pump();
      await t.tap(find.byKey(const ValueKey('citation-card')));
      expect(got?.path, '/workspace/a/b.pdf');
    });
    testWidgets(
      'non-previewable kind falls back to chip; out of workspace stays raw',
      (t) async {
        await t.pumpWidget(host('::$d{path="notes.md"}'));
        await t.pump();
        expect(find.byKey(const ValueKey('citation-card')), findsNothing);
        expect(allText(t), contains('notes.md'));
        await t.pumpWidget(host('::$d{path="foo/../../private.pdf"}'));
        await t.pump();
        expect(find.byKey(const ValueKey('citation-card')), findsNothing);
        expect(allText(t), contains(d));
      },
    );
    testWidgets(
      'streaming hides unclosed directive, later text visible; off by default',
      (t) async {
        await t.pumpWidget(
          host('正文\n::$d{path="docs/report.pdf"', streaming: true),
        );
        await t.pump();
        expect(allText(t), isNot(contains(d)));
        await t.pumpWidget(
          host('正文\n::$d{path="docs/report.pdf"\n后续说明仍然可见', streaming: true),
        );
        await t.pump();
        expect(allText(t), contains('后续说明仍然可见'));
        await t.pumpWidget(
          host(
            'x ::$d{path="docs/report.pdf"}',
            ctx: const MdContext(workspacePath: '/workspace'),
          ),
        );
        await t.pump();
        expect(allText(t), contains(d));
      },
    );
    testWidgets('custom card builder', (t) async {
      await t.pumpWidget(
        host(
          '::$d{path="docs/a.docx" artifact_kind="document"}',
          ctx: MdContext(
            renderCitations: true,
            workspacePath: '/w',
            citationCardBuilder: (c) => Text('CARD ${c.kind.name}'),
          ),
        ),
      );
      await t.pump();
      expect(find.text('CARD docx'), findsOneWidget);
    });
    testWidgets(
      'card tap opens documentPreviewBuilder route titled with the file',
      (t) async {
        CitationCardData? seen;
        await t.pumpWidget(
          host(
            '::$d{path="docs/r.pdf"}',
            ctx: MdContext(
              renderCitations: true,
              workspacePath: '/workspace',
              documentPreviewBuilder: (data) {
                seen = data;
                return const Text('PREVIEW BODY');
              },
            ),
          ),
        );
        await t.pump();
        await t.tap(find.byKey(const ValueKey('citation-card')));
        await t.pumpAndSettle();
        expect(find.text('PREVIEW BODY'), findsOneWidget);
        expect(find.text('r.pdf'), findsWidgets);
        expect(seen?.link.path, '/workspace/docs/r.pdf');
        expect(seen?.kind, CitationPreviewKind.pdf);
      },
    );
  });
}
