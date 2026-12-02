// Port of ui/src/gen-ui/domain/references.test.ts. Keep identical to the
// Rust parser tests (services tests/gen_ui_references.rs).
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/gen_ui_contract.dart';
import 'package:reev_session_pane/src/logic/gen_ui_references.dart';

const token = 'visualize{"path":"/work/demo.html"}';
const directive = '::visualize{path="/work/demo.html" title="工作区体积" mode="wide"}';
const jsonDirective = '::visualize{"path":"/work/demo.html","title":"贝塞尔曲线进阶"}';

void main() {
  group('Gen UI reference projection', () {
    test('renders the JSON directive emitted in a completed assistant response', () {
      expect(projectGenUiReferences('Before\n$jsonDirective\nAfter', true), [
        const GenUiTextPart('Before\n'),
        const GenUiReferencePart(
            GenUiReference(path: '/work/demo.html', title: '贝塞尔曲线进阶'), 7),
        const GenUiTextPart('\nAfter'),
      ]);
    });

    test('decodes JSON escapes without confusing quoted braces or directive text with boundaries', () {
      const reference = GenUiReference(
        path: r'C:\work area\demo.html',
        title: 'Group {A} and "B" ::visualize{path="x"}',
        mode: 'wide',
      );
      const json =
          r'{"path":"C:\\work area\\demo.html","title":"Group {A} and \"B\" ::visualize{path=\"x\"}","mode":"wide"}';
      expect(projectGenUiReferences('::visualize $json', true), [
        const GenUiReferencePart(reference, 0),
      ]);
    });

    test('renders the actual model directive with surrounding prose from a completed message', () {
      expect(projectGenUiReferences('Before\n$directive\nAfter', true), [
        const GenUiTextPart('Before\n'),
        const GenUiReferencePart(
            GenUiReference(path: '/work/demo.html', title: '工作区体积', mode: 'wide'), 7),
        const GenUiTextPart('\nAfter'),
      ]);
    });

    test('preserves original offsets for mixed and repeated marker formats', () {
      const text = '$directive\n$token\n$jsonDirective';
      final offsets = projectGenUiReferences(text, true)
          .whereType<GenUiReferencePart>()
          .map((part) => part.offset)
          .toList();
      expect(offsets, [0, directive.length + 1, directive.length + token.length + 2]);
    });

    test('uses directive quoting rules for braces, escaped quotes and Windows paths', () {
      const text =
          r'::visualize{path="C:\work area\demo.html" title="Group {A} and \"B\""}';
      expect(projectGenUiReferences(text, true), [
        const GenUiReferencePart(
            GenUiReference(
                path: r'C:\work area\demo.html', title: 'Group {A} and "B"'),
            0),
      ]);
    });

    for (final text in [
      '`$directive`',
      '```text\n$directive\n```',
      '~~~text\n$directive\n~~~',
      '<pre>$directive</pre>',
      '```text\n::visualize{path="',
      '`::visualize`',
      '`$jsonDirective`',
      '```text\n$jsonDirective\n```',
    ]) {
      test('keeps directive examples inert: $text', () {
        for (final completed in [true, false]) {
          expect(projectGenUiReferences(text, completed), [GenUiTextPart(text)]);
        }
      });
    }

    test('never mounts a streamed or interrupted directive and suppresses its partial prefix', () {
      for (final source in [directive, jsonDirective]) {
        for (var length = 2; length <= source.length; length++) {
          final parts = projectGenUiReferences('Before ${source.substring(0, length)}', false);
          expect(parts.any((part) => part is GenUiReferencePart), isFalse);
          expect(parts.whereType<GenUiTextPart>().toList(),
              [const GenUiTextPart('Before ')]);
        }
      }
      expect(projectGenUiReferences(directive, false), [const GenUiPendingPart()]);
      expect(projectGenUiReferences('::visualize{path="/work/demo.html"', true),
          [const GenUiInvalidPart()]);
    });

    for (final text in [
      '::visualize{path="https://example.com/demo.html"}',
      '::visualize{path="relative/demo.html"}',
      '::visualize{path="/work/../demo.html"}',
      '::visualize{path="/work/demo.html" mode="fullscreen"}',
      '::visualize{path="/work/demo.html" sessionId="other"}',
      '::visualize{title="No path"}',
      '::visualize{path:"/work/demo.html"}',
      '::visualize{"path":"/work/demo.html",}',
      '::visualize{"path":"/work/demo.html","sessionId":"other"}',
      '::visualize{"path":"/work/demo.html","mode":"fullscreen"}',
      '::visualize{"path":"/work/demo.html","title":7}',
      '::visualize{"path":"/work/../demo.html"}',
      '::visualize{"path":"https://example.com/demo.html"}',
      '::visualize{"path":"/work/demo.html"',
    ]) {
      test('rejects invalid directive parameters: $text', () {
        expect(projectGenUiReferences(text, true), [const GenUiInvalidPart()]);
      });
    }

    for (final text in [
      ':visualize{path="/work/demo.html"}',
      ':::visualize{path="/work/demo.html"}',
      '::visualizer{path="/work/demo.html"}',
    ]) {
      test('does not extend unrelated directive syntax: $text', () {
        expect(projectGenUiReferences(text, true), [GenUiTextPart(text)]);
      });
    }

    test('does not swallow prose after an unclosed JSON directive', () {
      const text = '::visualize{"path":"/work/demo.html"\nThis is ordinary prose.';
      expect(projectGenUiReferences(text, false), [const GenUiTextPart(text)]);
    });

    test('only executes references in completed assistant text', () {
      expect(
          projectGenUiReferences('before${token}after', true)
              .map((part) => part.runtimeType)
              .toList(),
          [GenUiTextPart, GenUiReferencePart, GenUiTextPart]);
      expect(projectGenUiReferences(token, false), [const GenUiPendingPart()]);
    });

    test('leaves quoted code inert and suppresses partial stream markers', () {
      expect(projectGenUiReferences('```html\nvis', false), [
        const GenUiTextPart('```html\nvis'),
      ]);
      expect(projectGenUiReferences('`$token`', true), [
        const GenUiTextPart('`$token`'),
      ]);
      expect(projectGenUiReferences('hellovisualize{"path":', false), [
        const GenUiTextPart('hello'),
        const GenUiPendingPart(),
      ]);
    });

    test('does not execute malformed paths and preserves repeated occurrences', () {
      expect(
        projectGenUiReferences('visualize{"path":"https://evil/a.html"}', true).first,
        isA<GenUiInvalidPart>(),
      );
      expect(
        projectGenUiReferences(token + token, true)
            .whereType<GenUiReferencePart>()
            .length,
        2,
      );
    });
  });
}
