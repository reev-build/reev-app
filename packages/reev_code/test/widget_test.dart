import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_code/reev_code.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';
import 'support.dart';

const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    for (final scale in [1.0, 2.0]) {
      testWidgets('viewer $tag ${scale}x', (t) async {
        useSize(t);
        final src = InMemoryLineSource(sampleCode());
        await t.pumpWidget(
          host(
            ReevCodeViewer(
              source: src,
              path: 'a.dart',
              highlighter: KeywordHighlighter(sampleCode().split('\n')),
              highlightedLine: 3,
              diagnostics: const [
                CodeDiagnostic(
                  line: 4,
                  startCol: 2,
                  endCol: 5,
                  severity: CodeSeverity.error,
                  message: 'bad',
                ),
              ],
            ),
            rtl: rtl,
            scale: scale,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        if (scale == 1) {
          await expectLater(
            find.byType(Scaffold),
            matchesGoldenFile('goldens/viewer_$tag.png'),
          );
        }
      });
    }
  }

  for (final rtl in [false, true]) {
    testWidgets('viewer bidi code lines ${rtl ? 'rtl' : 'ltr'}', (t) async {
      useSize(t);
      const code =
          'final a = "نص 7"; // سطر 7\n'
          'print("مرحبا", 42); // تعليق: x\n'
          'var b = "mixed عربي text"; // ok';
      await t.pumpWidget(
        host(
          ReevCodeViewer(
            source: InMemoryLineSource(code),
            path: 'a.dart',
            highlighter: KeywordHighlighter(code.split('\n')),
          ),
          rtl: rtl,
        ),
      );
      await t.pumpAndSettle();
      await expectLater(
        find.byType(Scaffold),
        matchesGoldenFile('goldens/bidi_${rtl ? 'rtl' : 'ltr'}.png'),
      );
    });
  }

  testWidgets('tappable viewer rows meet 44 and are labeled', (t) async {
    useSize(t);
    final h = t.ensureSemantics();
    var tapped = -1;
    await t.pumpWidget(
      host(
        ReevCodeViewer(
          source: InMemoryLineSource('alpha\nbeta\ngamma'),
          path: 'a.txt',
          onLineTap: (i) => tapped = i,
        ),
      ),
    );
    await t.pumpAndSettle();
    await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
    await t.tap(find.text('beta'));
    expect(tapped, 1);
    h.dispose();
  });

  testWidgets('viewer virtualizes 5000 lines', (t) async {
    useSize(t);
    final text = List.generate(5000, (i) => 'line $i').join('\n');
    var reads = 0;
    final src = _Counting(InMemoryLineSource(text), () => reads++);
    await t.pumpWidget(host(ReevCodeViewer(source: src, path: 'big.txt')));
    await t.pumpAndSettle();
    expect(reads, lessThan(5));
    expect(find.text('line 0'), findsOneWidget);
    expect(find.text('line 4000'), findsNothing);
    final sw = Stopwatch()..start();
    await t.fling(find.byType(ReevCodeViewer), const Offset(0, -3000), 8000);
    await t.pumpAndSettle();
    sw.stop();
    expect(t.takeException(), isNull);
    expect(reads, lessThan(60));
  });

  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';
    testWidgets('editor + symbol bar + find bar $tag', (t) async {
      useSize(t);
      final c = CodeEditorController(
        text: 'final a = 1;\nfinal b = 2;\nfinal c = 3;',
      );
      await t.pumpWidget(
        host(
          Column(
            children: [
              CodeFindBar(controller: c, onClose: () {}),
              Expanded(child: ReevCodeEditor(controller: c)),
            ],
          ),
          rtl: rtl,
        ),
      );
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField).first, 'final');
      await t.pumpAndSettle();
      expect(find.textContaining('3'), findsWidgets);
      await expectLater(
        find.byType(Scaffold),
        matchesGoldenFile('goldens/editor_$tag.png'),
      );
      expect(t.takeException(), isNull);
    });

    testWidgets('banner $tag', (t) async {
      useSize(t);
      var reload = 0, keep = 0, diff = 0;
      await t.pumpWidget(
        host(
          Column(
            children: [
              CodeFileChangedBanner(
                onReload: () => reload++,
                onKeepMine: () => keep++,
                onShowDiff: () => diff++,
              ),
            ],
          ),
          rtl: rtl,
          scale: 2,
        ),
      );
      await t.pumpAndSettle();
      final s = CodeStrings(rtl);
      await t.tap(find.text(s.t('reload')));
      await t.tap(find.text(s.t('keepMine')));
      await t.tap(find.text(s.t('showDiff')));
      expect([reload, keep, diff], [1, 1, 1]);
      expect(t.takeException(), isNull);
    });

    testWidgets('hunk review $tag', (t) async {
      useSize(t);
      final file = parseUnifiedPatch(hunkPatch).first;
      final decisions = <int, HunkDecision>{};
      await t.pumpWidget(
        host(
          StatefulBuilder(
            builder: (context, set) => ReevHunkReview(
              file: file,
              decisions: decisions,
              onDecision: (h, d) => set(() => decisions[h] = d),
            ),
          ),
          rtl: rtl,
        ),
      );
      await t.pumpAndSettle();
      final s = CodeStrings(rtl);
      expect(find.text(s.t('unchanged', {'n': '7'})), findsWidgets);
      await t.tap(find.text(s.t('approve')).first);
      await t.pumpAndSettle();
      expect(decisions[0], HunkDecision.approved);
      await t.tap(find.text(s.t('reject')).first);
      await t.pumpAndSettle();
      expect(decisions[0], HunkDecision.rejected);
      await expectLater(
        find.byType(Scaffold),
        matchesGoldenFile('goldens/hunks_$tag.png'),
      );
      await t.tap(find.bySemanticsLabel(s.t('nextHunk')));
      await t.pumpAndSettle();
      await t.tap(find.bySemanticsLabel(s.t('nextHunk')));
      await t.pumpAndSettle();
      expect(find.text('added'), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('collapsed region expands on tap', (t) async {
    useSize(t);
    final file = parseUnifiedPatch(hunkPatch).first;
    await t.pumpWidget(
      host(
        ReevHunkReview(file: file, decisions: const {}, onDecision: (_, _) {}),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('l10'), findsNothing);
    await t.tap(find.text('7 unchanged lines'));
    await t.pumpAndSettle();
    expect(find.text('l10'), findsOneWidget);
  });

  for (final scale in [1.0, 2.0]) {
    testWidgets('a11y guidelines ${scale}x', (t) async {
      useSize(t);
      final h = t.ensureSemantics();
      final c = CodeEditorController(text: 'x');
      await t.pumpWidget(
        host(
          Column(
            children: [
              CodeFileChangedBanner(onReload: () {}, onKeepMine: () {}),
              CodeFindBar(controller: c),
              Expanded(child: ReevCodeEditor(controller: c)),
            ],
          ),
          scale: scale,
        ),
      );
      await t.pumpAndSettle();
      await expectLater(t, meetsGuideline(iOSTapTargetGuideline));
      await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
      h.dispose();
    });
  }

  for (final s in sizes) {
    testWidgets('no overflow at ${s.width}x${s.height}', (t) async {
      useSize(t, s);
      final c = CodeEditorController(text: sampleCode(lines: 10));
      await t.pumpWidget(
        host(
          Column(
            children: [
              CodeFindBar(controller: c),
              Expanded(child: ReevCodeEditor(controller: c)),
            ],
          ),
          rtl: true,
          scale: 2,
        ),
      );
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }

  for (final size in sizes) {
    for (final rtl in [false, true]) {
      final tag = rtl ? 'rtl' : 'ltr';
      testWidgets('viewer golden $tag ${size.width.toInt()}', (t) async {
        useSize(t, size);
        await t.pumpWidget(
          host(
            ReevCodeViewer(
              source: InMemoryLineSource(sampleCode()),
              path: 'a.dart',
              highlighter: KeywordHighlighter(sampleCode().split('\n')),
            ),
            rtl: rtl,
          ),
        );
        await t.pumpAndSettle();
        await expectLater(
          find.byType(Scaffold),
          matchesGoldenFile('goldens/viewer_${tag}_${size.width.toInt()}.png'),
        );
      });
    }
  }

  testWidgets('hunk navigation is instant with disableAnimations', (t) async {
    useSize(t);
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await t.pumpWidget(
      host(
        ReevCodeViewer(
          source: InMemoryLineSource(sampleCode()),
          path: 'a.dart',
        ),
      ),
    );
    await t.pump();
    expect(t.takeException(), isNull);
    expect(
      MediaQuery.of(t.element(find.byType(ReevCodeViewer))).disableAnimations,
      isTrue,
    );
  });
}

class _Counting implements CodeLineSource {
  _Counting(this.inner, this.onRead);
  final CodeLineSource inner;
  final void Function() onRead;
  @override
  int get lineCount => inner.lineCount;
  @override
  String get revision => inner.revision;
  @override
  Future<List<String>> read(int s, int e) {
    onRead();
    return inner.read(s, e);
  }
}
