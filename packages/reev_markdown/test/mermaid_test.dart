import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

// 1x1 transparent PNG
final _png = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
);

class FakeWorker implements MermaidWorker {
  FakeWorker({
    this.delay = Duration.zero,
    this.fail = false,
    this.hang = false,
  });
  final Duration delay;
  final bool fail, hang;
  int active = 0, maxActive = 0, calls = 0;
  bool disposed = false;
  final seen = <String>[];
  Map<String, String>? lastVars;
  @override
  Future<MermaidOutput> render(
    String code, {
    required Map<String, String> themeVariables,
  }) async {
    calls++;
    active++;
    if (active > maxActive) maxActive = active;
    seen.add(code);
    lastVars = themeVariables;
    try {
      if (hang) await Completer<void>().future;
      await Future<void>.delayed(delay);
      if (fail) throw MermaidRenderException('Parse error');
      return MermaidOutput(png: Uint8List.fromList(_png), svg: '<svg/>');
    } finally {
      active--;
    }
  }

  @override
  Future<void> dispose() async => disposed = true;
}

void main() {
  group('budget (oracle: mermaidRenderBudget.test.ts + constants)', () {
    test('ordinary diagram renders; constants match web', () {
      expect(resolveMermaidDecision('graph TD\nA-->B').shouldRender, isTrue);
      expect(
        [mermaidMaxSourceChars, mermaidMaxLines, mermaidMaxComplexity],
        [20000, 600, 1500],
      );
    });
    test('hidden/backgrounded skips', () {
      expect(
        resolveMermaidDecision('graph TD\nA-->B', appVisible: false).reason,
        MermaidSkipReason.appBackgrounded,
      );
    });
    test('line budget', () {
      final src = [
        'graph TD',
        ...List.generate(mermaidMaxLines + 1, (i) => 'A$i-->A${i + 1}'),
      ].join('\n');
      expect(
        resolveMermaidDecision(src).reason,
        MermaidSkipReason.lineCountTooLarge,
      );
    });
    test('size budget', () {
      expect(
        resolveMermaidDecision('graph TD\n${'A' * 20001}').reason,
        MermaidSkipReason.sourceTooLarge,
      );
    });
    test('complexity budget: 500 lines x (edge + node tokens) > 1500', () {
      final src = [
        'graph TD',
        ...List.generate(500, (i) => 'N$i[Label] --> M$i[Other]'),
      ].join('\n');
      final d = resolveMermaidDecision(src);
      expect(d.metrics.edgeTokens, 500);
      expect(d.metrics.nodeTokens, greaterThanOrEqualTo(500));
      expect(d.reason, MermaidSkipReason.complexityTooLarge);
    });
  });

  group('service', () {
    test(
      'serial queue: never two renders at once; cache returns same output',
      () async {
        final w = FakeWorker(delay: const Duration(milliseconds: 20));
        final s = MermaidService(workerFactory: () => w);
        final vars = {'a': '#000000'};
        final fs = [
          for (var i = 0; i < 5; i++) s.render('graph TD\nA$i-->B', vars),
        ];
        await Future.wait(fs);
        expect(w.maxActive, 1);
        expect(w.calls, 5);
        final again = await s.render('graph TD\nA0-->B', vars);
        expect(w.calls, 5);
        expect(s.cacheHits, 1);
        expect(again.png, isNotEmpty);
        // same source queued twice at once renders once
        final w2 = FakeWorker(delay: const Duration(milliseconds: 20));
        final s2 = MermaidService(workerFactory: () => w2);
        await Future.wait([
          s2.render('graph TD\nX-->Y', vars),
          s2.render('graph TD\nX-->Y', vars),
        ]);
        expect(w2.calls, 1);
        await s.dispose();
        await s2.dispose();
      },
    );
    test('different theme = different cache entry', () async {
      final w = FakeWorker();
      final s = MermaidService(workerFactory: () => w);
      await s.render('graph TD\nA-->B', {'t': '#fff'});
      await s.render('graph TD\nA-->B', {'t': '#000'});
      expect(w.calls, 2);
      await s.dispose();
    });
    test('budget skip throws unless forced', () async {
      final w = FakeWorker();
      final s = MermaidService(workerFactory: () => w);
      final big = 'graph TD\n${'A' * 20001}';
      await expectLater(
        s.render(big, {}),
        throwsA(
          isA<MermaidRenderException>().having(
            (e) => e.message,
            'm',
            'budget:sourceTooLarge',
          ),
        ),
      );
      expect(w.calls, 0);
      await s.render(big, {}, force: true);
      expect(w.calls, 1);
      s.appVisible = false;
      await expectLater(
        s.render('graph TD\nQ-->R', {}),
        throwsA(isA<MermaidRenderException>()),
      );
      await s.dispose();
    });
    test(
      'timeout destroys the hung worker and a new one is created next time',
      () async {
        var made = 0;
        final workers = <FakeWorker>[];
        final s = MermaidService(
          timeout: const Duration(milliseconds: 50),
          workerFactory: () {
            made++;
            final w = made == 1 ? FakeWorker(hang: true) : FakeWorker();
            workers.add(w);
            return w;
          },
        );
        await expectLater(
          s.render('graph TD\nA-->B', {}),
          throwsA(
            isA<MermaidRenderException>().having(
              (e) => e.message,
              'm',
              'timeout',
            ),
          ),
        );
        expect(workers[0].disposed, isTrue);
        await s.render('graph TD\nC-->D', {});
        expect(made, 2);
        await s.dispose();
      },
    );
    test('idle timer destroys the worker', () async {
      final w = FakeWorker();
      final s = MermaidService(
        workerFactory: () => w,
        idleDispose: const Duration(milliseconds: 30),
      );
      await s.render('graph TD\nA-->B', {});
      expect(w.disposed, isFalse);
      await Future<void>.delayed(const Duration(milliseconds: 80));
      expect(w.disposed, isTrue);
    });
    test('cache byte cap evicts oldest', () async {
      final w = FakeWorker();
      final s = MermaidService(
        workerFactory: () => w,
        maxCacheBytes: 3 * (_png.length + 5),
      );
      for (var i = 0; i < 10; i++) {
        await s.render('graph TD\nA$i-->B', {});
      }
      expect(s.cacheEntries, lessThanOrEqualTo(3));
      expect(s.cacheBytes, lessThanOrEqualTo(3 * (_png.length + 5)));
      await s.dispose();
    });
    test('theme vars are plain #rrggbb (no oklab/color-mix)', () {
      final v = MermaidService.themeVars(MdTheme.dark());
      expect(
        v.values.every((x) => RegExp(r'^#[0-9a-f]{6}$').hasMatch(x)),
        isTrue,
      );
    });
    test(
      'source reaches worker verbatim (no escaping/concatenation)',
      () async {
        final w = FakeWorker();
        final s = MermaidService(workerFactory: () => w);
        const evil = 'graph TD\nA["x\'); alert(1);//"]-->B';
        await s.render(evil, {});
        expect(w.seen.single, evil);
        await s.dispose();
      },
    );
  });

  Widget host(Widget child) => MaterialApp(
    home: Scaffold(body: SingleChildScrollView(child: child)),
  );

  group('widget', () {
    testWidgets(
      'fence: no render while streaming; image after complete; tap opens full-screen',
      (t) async {
        final w = FakeWorker();
        final svc = MermaidService(workerFactory: () => w);
        const md = '```mermaid\ngraph TD\nA-->B\n```';
        await t.pumpWidget(
          host(
            MarkdownView(
              text: md,
              streaming: true,
              context: MdContext(mermaid: svc),
            ),
          ),
        );
        expect(w.calls, 0);
        expect(find.byKey(const ValueKey('code-lang')), findsOneWidget);
        await t.pumpWidget(
          host(
            MarkdownView(
              text: md,
              context: MdContext(mermaid: svc),
            ),
          ),
        );
        expect(find.byKey(const ValueKey('mermaid-loading')), findsOneWidget);
        await t.pump(const Duration(milliseconds: 10));
        await t.pump();
        expect(find.byKey(const ValueKey('mermaid-image')), findsOneWidget);
        await t.tap(find.byKey(const ValueKey('mermaid-image')));
        await t.pumpAndSettle();
        expect(find.byType(InteractiveViewer), findsOneWidget);
        await svc.dispose();
      },
    );
    testWidgets('unlabeled fence with diagram keyword is detected', (t) async {
      final w = FakeWorker();
      final svc = MermaidService(workerFactory: () => w);
      await t.pumpWidget(
        host(
          MarkdownView(
            text: '```\nsequenceDiagram\nA->>B: hi\n```',
            context: MdContext(mermaid: svc),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 10));
      await t.pump();
      expect(w.calls, 1);
      await svc.dispose();
    });
    testWidgets('failure falls back to source + note', (t) async {
      final svc = MermaidService(workerFactory: () => FakeWorker(fail: true));
      await t.pumpWidget(
        host(
          MarkdownView(
            text: '```mermaid\ngraph TD\nA-->\n```',
            context: MdContext(mermaid: svc),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 10));
      await t.pump();
      expect(find.byKey(const ValueKey('mermaid-note')), findsOneWidget);
      expect(find.byKey(const ValueKey('code-lang')), findsOneWidget);
      expect(find.byKey(const ValueKey('mermaid-force')), findsNothing);
      await svc.dispose();
    });
    testWidgets('budget skip shows Render anyway; pressing it renders', (
      t,
    ) async {
      final w = FakeWorker();
      final svc = MermaidService(workerFactory: () => w);
      final big = 'graph TD\n${'A' * 20001}';
      await t.pumpWidget(
        host(
          MarkdownView(
            text: '```mermaid\n$big\n```',
            context: MdContext(mermaid: svc),
          ),
        ),
      );
      await t.pump();
      await t.pump();
      expect(find.byKey(const ValueKey('mermaid-force')), findsOneWidget);
      expect(w.calls, 0);
      await t.ensureVisible(find.byKey(const ValueKey('mermaid-force')));
      await t.pump();
      await t.tap(find.byKey(const ValueKey('mermaid-force')));
      await t.pump(const Duration(milliseconds: 10));
      await t.pump();
      expect(w.calls, 1);
      expect(find.byKey(const ValueKey('mermaid-image')), findsOneWidget);
      await svc.dispose();
    });
    testWidgets('non-mermaid fences are untouched', (t) async {
      final w = FakeWorker();
      final svc = MermaidService(workerFactory: () => w);
      await t.pumpWidget(
        host(
          MarkdownView(
            text: '```dart\nvoid main(){}\n```',
            context: MdContext(mermaid: svc),
          ),
        ),
      );
      expect(find.byKey(const ValueKey('mermaid-loading')), findsNothing);
      expect(w.calls, 0);
      await svc.dispose();
    });
  });
}
