import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

final _png = Uint8List.fromList(
  base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  ),
);

void main() {
  group(
    'artifact image refs (oracle: shared/markdownArtifactImages.test.ts)',
    () {
      test('extracts only image destinations, dedupes', () {
        expect(
          extractArtifactImageRefs(
            [
              '![first](zcode-artifact://session/a)',
              '[download](zcode-artifact://session/not-an-image)',
              '![again](<zcode-artifact://session/a> "preview")',
              "![second](zcode-artifact://session/b 'title')",
            ].join('\n'),
          ),
          ['zcode-artifact://session/a', 'zcode-artifact://session/b'],
        );
      });
      test('fenced code does not authorize', () {
        expect(
          extractArtifactImageRefs(
            '```md\n![secret](zcode-artifact://session/secret)\n```\n![ok](zcode-artifact://session/ok)',
          ),
          ['zcode-artifact://session/ok'],
        );
      });
      test('rewrite + decode roundtrip', () {
        final r = rewriteArtifactImageSources(
          'before ![shot](zcode-artifact://session/shot-1) after',
        );
        expect(r, isNot(contains('zcode-artifact://')));
        final src = RegExp(r'!\[shot\]\(([^)]+)\)').firstMatch(r)![1]!;
        expect(
          decodeArtifactImageSource(src),
          'zcode-artifact://session/shot-1',
        );
        expect(
          decodeArtifactImageSource(
            '/__zcode_artifact_image__/https%3A%2F%2Fevil',
          ),
          isNull,
        );
      });
      test('leaves normal images, links, fenced examples unchanged', () {
        final md = [
          '![web](https://example.com/image.png)',
          '[artifact](zcode-artifact://session/file)',
          '```md',
          '![example](zcode-artifact://session/example)',
          '```',
        ].join('\n');
        expect(rewriteArtifactImageSources(md), md);
      });
    },
  );

  Widget host(String text, MdContext ctx) => MaterialApp(
    home: Scaffold(
      body: SingleChildScrollView(
        child: MarkdownView(text: text, context: ctx),
      ),
    ),
  );

  group('image widgets', () {
    testWidgets(
      'artifact image goes through session-scoped reader, shows Image',
      (t) async {
        String? gotSession, gotRef;
        final ctx = MdContext(
          images: MdImageResolver(
            sessionId: 's1',
            readArtifact: (s, r) async {
              gotSession = s;
              gotRef = r;
              return _png;
            },
          ),
        );
        await t.pumpWidget(host('![shot](zcode-artifact://s1/shot-1)', ctx));
        await t.pump();
        await t.pump();
        expect(gotSession, 's1');
        expect(gotRef, 'zcode-artifact://s1/shot-1');
        expect(find.byType(Image), findsOneWidget);
      },
    );
    testWidgets('artifact without a reader/session is blocked (no fetch)', (
      t,
    ) async {
      await t.pumpWidget(
        host('![shot](zcode-artifact://s1/shot-1)', const MdContext()),
      );
      expect(find.byKey(const ValueKey('image-error')), findsOneWidget);
      expect(find.byType(Image), findsNothing);
    });
    testWidgets('reader failure shows failed placeholder', (t) async {
      final ctx = MdContext(
        images: MdImageResolver(
          sessionId: 's',
          readArtifact: (s, r) async => throw Exception('nope'),
        ),
      );
      await t.pumpWidget(host('![shot](zcode-artifact://s/x)', ctx));
      await t.pump();
      await t.pump();
      expect(find.textContaining('failed to load'), findsOneWidget);
    });
    testWidgets(
      'local workspace image via readLocalImage; traversal / non-image blocked',
      (t) async {
        final reads = <String>[];
        final ctx = MdContext(
          workspacePath: '/ws',
          images: MdImageResolver(
            readLocalImage: (p) async {
              reads.add(p);
              return _png;
            },
          ),
        );
        await t.pumpWidget(
          host(
            '![a](./img/a.png)\n\n![b](../../etc/x.png)\n\n![c](./notes.txt)\n\n![d](file:///etc/passwd)\n\n![e](javascript:alert(1))',
            ctx,
          ),
        );
        await t.pump();
        await t.pump();
        expect(reads, ['/ws/img/a.png']);
        expect(find.byKey(const ValueKey('image-error')), findsNWidgets(4));
      },
    );
    testWidgets('consecutive images group into one wrap', (t) async {
      final ctx = MdContext(
        images: MdImageResolver(
          sessionId: 's',
          readArtifact: (s, r) async => _png,
        ),
      );
      await t.pumpWidget(
        host('![a](zcode-artifact://s/1)\n![b](zcode-artifact://s/2)', ctx),
      );
      await t.pump();
      await t.pump();
      expect(find.byType(Wrap), findsOneWidget);
      expect(find.byType(Image), findsNWidgets(2));
    });
    testWidgets('oversize bytes refused', (t) async {
      final ctx = MdContext(
        images: MdImageResolver(
          sessionId: 's',
          maxBytes: 10,
          readArtifact: (s, r) async => _png,
        ),
      );
      await t.pumpWidget(host('![a](zcode-artifact://s/1)', ctx));
      await t.pump();
      await t.pump();
      expect(find.textContaining('too large'), findsOneWidget);
    });
  });

  group('long unbroken run guard (SP-2 quadratic parse)', () {
    test('100KB no-space paragraph parses fast as plain text', () {
      final blob = 'A' * 100000;
      final sw = Stopwatch()..start();
      final e = MdEngine();
      final b = e.update('before\n\n$blob\n\nafter **x**', streaming: false);
      expect(sw.elapsedMilliseconds, lessThan(500));
      expect(b.length, 3);
    });
    test(
      'streamed 32KB base64-ish line stays within frame budget per delta',
      () {
        final blob = List.generate(
          32000,
          (i) => 'abcdefghijklmnopqrstuvwxyz0123456789+/'[i % 38],
        ).join();
        final e = MdEngine();
        final sw = Stopwatch()..start();
        var worst = 0;
        for (var i = 500; i <= blob.length; i += 500) {
          final t0 = sw.elapsedMicroseconds;
          e.update('data: ${blob.substring(0, i)}', streaming: true);
          worst = worst > sw.elapsedMicroseconds - t0
              ? worst
              : sw.elapsedMicroseconds - t0;
        }
        // ignore: avoid_print
        print('worst delta on 32KB unbroken stream: ${worst / 1000} ms');
        expect(worst / 1000, lessThan(150));
      },
    );
    testWidgets('renders the blob as selectable plain text without hanging', (
      t,
    ) async {
      await t.pumpWidget(host('${'Z' * 5000}', const MdContext()));
      expect(t.takeException(), isNull);
    });
  });
}
