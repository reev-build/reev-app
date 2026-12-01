import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

const _patch = '''--- a/lib/counter.dart
+++ b/lib/counter.dart
@@ -10,6 +10,8 @@ class Counter {
   int value = 0;
 
-  void increment() => value += 1;
+  void increment({int by = 1}) {
+    value += by;
+  }
 
   void reset() => value = 0;
 }''';

String _longPatch() {
  final add = List.generate(1300, (i) => '+line-${i + 1}');
  return ['--- a/demo.json', '+++ b/demo.json', '@@ -0,0 +1,1300 @@', ...add]
      .join('\n');
}

const _ar = ReevDiffLabels(
  truncatedLines: _arTrunc,
  unmodifiedLines: _arUnmod,
);
String _arTrunc(int n) => 'تم حذف $n سطر من العرض';
String _arUnmod(int n) => '$n سطر بدون تغيير';

Widget _host(ThemeData theme, TextDirection dir, Widget child,
    {double scale = 1, Size size = const Size(390, 420)}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: theme,
    home: Directionality(
      textDirection: dir,
      child: MediaQuery(
        data: MediaQueryData(size: size, textScaler: TextScaler.linear(scale)),
        child: Scaffold(
          backgroundColor: theme.scaffoldBackgroundColor,
          body: SizedBox(height: size.height, child: child),
        ),
      ),
    ),
  );
}

void main() {
  final themes = {'light': ReevTheme.zaiLight(), 'dark': ReevTheme.zaiDark()};
  final dirs = {'ltr': TextDirection.ltr, 'rtl': TextDirection.rtl};

  testWidgets('safe patch renders the rich view, not the fallback', (t) async {
    await t.pumpWidget(_host(themes['dark']!, TextDirection.ltr,
        const ReevDiffViewer.patch(patch: _patch)));
    expect(find.byType(ReevRichDiffView), findsOneWidget);
    expect(find.byType(ReevLightweightDiffPreview), findsNothing);
  });

  testWidgets('oversized patch uses lightweight view with marker row', (t) async {
    await t.pumpWidget(_host(themes['dark']!, TextDirection.ltr,
        ReevDiffViewer.patch(patch: _longPatch(), labels: _ar), size: const Size(390, 900)));
    expect(find.byType(ReevLightweightDiffPreview), findsOneWidget);
    // 800 rows, lazily built: far fewer than 800 widgets exist.
    expect(find.byType(ListView), findsWidgets);
    final built = find.byType(Text).evaluate().length;
    expect(built, lessThan(120));
  });

  testWidgets('alpha constants are the original 14% / 18%', (t) async {
    const s = ReevDiffStyle.original;
    expect(s.rowAlpha, 0.14);
    expect(s.gutterAlpha, 0.18);
    expect(s.barWidth, 3);
    final theme = themes['light']!;
    await t.pumpWidget(_host(theme, TextDirection.ltr,
        const ReevDiffViewer.patch(patch: _patch)));
    final colors = theme.extension<ReevColors>()!;
    final boxes = t.widgetList<ColoredBox>(find.byType(ColoredBox)).map((b) => b.color);
    expect(boxes, contains(colors.diffAdded.withValues(alpha: 0.14)));
    expect(boxes, contains(colors.diffRemoved.withValues(alpha: 0.14)));
  });

  testWidgets('contents diff: tapping separator expands unmodified lines', (t) async {
    final before = List.generate(40, (i) => 'l${i + 1}').join('\n');
    final after = before.replaceFirst('l20', 'L20');
    await t.pumpWidget(_host(themes['dark']!, TextDirection.ltr,
        ReevDiffViewer.contents(before: before, after: after),
        size: const Size(390, 1200)));
    expect(find.text('16 unmodified lines'), findsOneWidget);
    expect(find.text('l1'), findsNothing);
    await t.tap(find.text('16 unmodified lines'));
    await t.pump();
    expect(find.text('l1'), findsOneWidget);
  });

  testWidgets('no overflow at 2.0x text scale (scroll and wrap)', (t) async {
    for (final wrap in [false, true]) {
      await t.pumpWidget(_host(themes['dark']!, TextDirection.rtl,
          ReevDiffViewer.patch(patch: _patch, wrapLongLines: wrap, labels: _ar),
          scale: 2.0));
      expect(t.takeException(), isNull);
    }
  });

  testWidgets('horizontal scroll keeps the gutter sticky', (t) async {
    final long = 'x' * 300;
    final patch = '--- a/a.dart\n+++ b/a.dart\n@@ -1,1 +1,1 @@\n-old\n+$long';
    await t.pumpWidget(_host(themes['dark']!, TextDirection.ltr,
        ReevDiffViewer.patch(patch: patch)));
    final num = find.text('1').first;
    final before = t.getTopLeft(num).dx;
    await t.drag(find.byType(SingleChildScrollView), const Offset(-400, 0));
    await t.pump();
    expect(t.getTopLeft(num).dx, closeTo(before, 0.5));
    expect(t.takeException(), isNull);
  });

  testWidgets('picks up the Reev dark theme from material_ui with no explicit colors', (t) async {
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      darkTheme: ReevTheme.zaiDark(),
      themeMode: ThemeMode.dark,
      home: const Scaffold(body: ReevDiffViewer.patch(patch: _patch)),
    ));
    final dark = ReevTheme.zaiDark().extension<ReevColors>()!;
    final light = ReevTheme.zaiLight().extension<ReevColors>()!;
    final boxes = t.widgetList<ColoredBox>(find.byType(ColoredBox)).map((b) => b.color).toList();
    expect(boxes, contains(dark.diffAdded.withValues(alpha: 0.14)));
    expect(boxes, isNot(contains(light.diffAdded.withValues(alpha: 0.14))));
    expect(boxes, contains(dark.background));
  });

  testWidgets('line numbers can be hidden', (t) async {
    await t.pumpWidget(_host(themes['dark']!, TextDirection.ltr,
        const ReevDiffViewer.patch(patch: _patch, showLineNumbers: false)));
    expect(find.text('10'), findsNothing);
  });

  testWidgets('no BackdropFilter anywhere', (t) async {
    await t.pumpWidget(_host(themes['dark']!, TextDirection.ltr,
        const ReevDiffViewer.patch(patch: _patch)));
    expect(find.byType(BackdropFilter), findsNothing);
  });

  for (final tn in themes.keys) {
    for (final dn in dirs.keys) {
      final theme = themes[tn]!;
      final dir = dirs[dn]!;
      final labels = dn == 'rtl' ? _ar : const ReevDiffLabels();
      testWidgets('golden rich $tn $dn', (t) async {
        await t.pumpWidget(_host(theme, dir,
            ReevDiffViewer.patch(patch: _patch, labels: labels), size: const Size(390, 260)));
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/rich_${tn}_$dn.png'));
      });
      testWidgets('golden lightweight $tn $dn', (t) async {
        final marker = buildTruncatedMarkerLine(501);
        await t.pumpWidget(_host(
            theme,
            dir,
            ReevLightweightDiffPreview(
              labels: labels,
              lines: [
                ' import "package:flutter/widgets.dart";',
                '-final old = 1;',
                '+final next = 2; // تعليق عربي',
                ' void main() {}',
                marker,
                '+tail',
              ],
            ),
            size: const Size(390, 200)));
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/light_${tn}_$dn.png'));
      });
      testWidgets('golden contents+separator $tn $dn', (t) async {
        final before = List.generate(40, (i) => 'let v$i = $i;').join('\n');
        final after = before.replaceFirst('let v20 = 20;', 'let v20 = 21; // تغيير');
        await t.pumpWidget(_host(theme, dir,
            ReevDiffViewer.contents(before: before, after: after, labels: labels),
            size: const Size(390, 280)));
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/contents_${tn}_$dn.png'));
      });
    }
  }

  testWidgets('golden wrap mode dark rtl', (t) async {
    await t.pumpWidget(_host(
        themes['dark']!,
        TextDirection.rtl,
        const ReevDiffViewer.patch(
          patch: '--- a/a.dart\n+++ b/a.dart\n@@ -1,2 +1,2 @@\n keep\n-final a = "a very long string that must wrap onto the next visual row inside the narrow pane";\n+final a = "a very long replacement string that must wrap onto the next visual row inside the narrow pane";',
          wrapLongLines: true,
        ),
        size: const Size(390, 240)));
    await expectLater(find.byType(Scaffold),
        matchesGoldenFile('goldens/wrap_dark_rtl.png'));
  });

  for (final w in [390.0, 412.0, 430.0]) {
    for (final tn in themes.keys) {
      testWidgets('golden width ${w.toInt()} $tn rtl', (t) async {
        t.view.devicePixelRatio = 2;
        t.view.physicalSize = Size(w * 2, 200 * 2);
        addTearDown(t.view.reset);
        await t.pumpWidget(_host(themes[tn]!, TextDirection.rtl,
            ReevDiffViewer.patch(patch: _patch, labels: _ar),
            size: Size(w, 200)));
        expect(t.takeException(), isNull);
        await expectLater(find.byType(Scaffold),
            matchesGoldenFile('goldens/w${w.toInt()}_${tn}_rtl.png'));
      });
    }
  }
}
