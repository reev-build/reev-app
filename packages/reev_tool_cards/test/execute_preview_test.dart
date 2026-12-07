// The Bash card's live output window: the strict parse, the precedence, and
// the two element ids the reference uses to tell a running window from a
// settled result (execute.tsx:313-326 @82a618d4, ExecuteOutput.tsx).
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
            body: SizedBox(
                width: 360, child: SingleChildScrollView(child: child))),
      ),
    );

Map<String, Object?> preview({
  String text = 'tail',
  String fullText = 'tail',
  int totalLines = 40,
  int totalBytes = 4096,
  bool linesEstimated = false,
}) =>
    {
      'text': text,
      'fullText': fullText,
      'totalLines': totalLines,
      'totalBytes': totalBytes,
      'linesEstimated': linesEstimated,
    };

ToolCallRow row(String status,
        {Object? outputPreview, String? output = 'the result'}) =>
    ToolCallRow.fromJson(<String, Object?>{
      'toolCallId': 't1',
      'toolName': 'Bash',
      'status': status,
      'input': {'command': 'npm test'},
      if (outputPreview != null) 'outputPreview': outputPreview,
      if (output != null) 'output': {'text': output},
    });

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');

  group('strict parse', () {
    test('the exact five keys parse', () {
      final p = ExecutionOutputPreview.parse(preview());
      expect(p?.fullText, 'tail');
      expect(p?.totalBytes, 4096);
      expect(p?.linesEstimated, false);
    });

    test('an extra key is not a preview', () {
      final extra = {...preview(), 'unexpected': 1};
      expect(ExecutionOutputPreview.parse(extra), isNull);
    });

    test('a wrong type or a negative count is not a preview', () {
      expect(ExecutionOutputPreview.parse({...preview(), 'totalLines': -1}),
          isNull);
      expect(ExecutionOutputPreview.parse({...preview(), 'linesEstimated': 'no'}),
          isNull);
      expect(ExecutionOutputPreview.parse({...preview(), 'text': 3}), isNull);
    });

    test('over the 4 KiB cap is not a preview', () {
      expect(
          ExecutionOutputPreview.parse(
              preview(text: 'x' * 4097, fullText: 'x' * 4097)),
          isNull);
    });

    test('the old bare-string shape is not a preview', () {
      expect(ExecutionOutputPreview.parse('running tests...'), isNull);
    });
  });

  group('precedence', () {
    test('a running row shows the preview window, not the result', () {
      final s = reg.build(
          row('running',
              outputPreview: preview(text: 'live tail', fullText: 'live tail')),
          ctx);
      expect(s.bodyText, 'live tail');
      expect(s.isRunning, true);
    });

    test('a finished row shows the result even if a preview is present', () {
      final s = reg.build(
          row('success', outputPreview: preview(fullText: 'stale window')),
          ctx);
      expect(s.bodyText, 'the result');
    });

    test('a failed running row with no preview falls back to the error', () {
      final s = reg.build(
          ToolCallRow.fromJson(<String, Object?>{
            'toolCallId': 't1',
            'toolName': 'Bash',
            'status': 'error',
            'input': {'command': 'npm test'},
            'error': {'message': 'exit 1'},
          }),
          ctx);
      expect(s.bodyText, 'exit 1');
    });
  });

  group('following', () {
    String lines(int n) => [for (var i = 1; i <= n; i++) 'line $i'].join('\n');

    Widget card(int n) => host(ToolCard(l10n: stringsFor('en'), 
        id: 'a',
        spec: reg.build(
            row('running',
                outputPreview: preview(
                    text: lines(n), fullText: lines(n), totalLines: n)),
            ctx)));

    String shown(WidgetTester t) => t
        .widget<Text>(find.byKey(const Key('bash-output-preview-full')))
        .data!;

    ScrollController windowController(WidgetTester t) => t
        .widget<SingleChildScrollView>(find.byKey(const Key('bash-output-scroll')))
        .controller!;

    testWidgets('a growing window follows the bottom until the reader scrolls up',
        (t) async {
      await t.pumpWidget(card(20));
      await t.tap(find.text('npm test').first);
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));
      expect(shown(t).endsWith('line 20'), isTrue);

      // Scroll up: the window freezes on what was showing.
      final sc = windowController(t);
      sc.jumpTo(sc.position.maxScrollExtent - 60);
      await t.pump();
      final frozen = shown(t);
      await t.pumpWidget(card(25));
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));
      expect(shown(t), frozen);
      expect(shown(t).endsWith('line 25'), isFalse);
    });

    testWidgets('scrolling back to the bottom resumes following', (t) async {
      await t.pumpWidget(card(20));
      await t.tap(find.text('npm test').first);
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));
      final sc = windowController(t);
      sc.jumpTo(sc.position.maxScrollExtent - 60);
      await t.pump();
      sc.jumpTo(sc.position.maxScrollExtent);
      await t.pump();
      await t.pumpWidget(card(25));
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));
      expect(shown(t).endsWith('line 25'), isTrue);
    });
  });

  group('the window element', () {
    testWidgets('a running row carries the preview id', (t) async {
      await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
          id: 'a',
          spec: reg.build(
              row('running',
                  outputPreview:
                      preview(text: 'live tail', fullText: 'live tail')),
              ctx))));
      await t.tap(find.text('npm test').first);
      await t.pump();
      await t.pump(const Duration(milliseconds: 300));
      expect(find.byKey(const Key('bash-output-preview-full')), findsOneWidget);
      expect(find.byKey(const Key('bash-result-output')), findsNothing);
    });

    testWidgets('a settled row carries the result id', (t) async {
      await t.pumpWidget(host(
          ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(row('success'), ctx))));
      await t.tap(find.text('npm test').first);
      await t.pumpAndSettle();
      expect(find.byKey(const Key('bash-result-output')), findsOneWidget);
      expect(find.byKey(const Key('bash-output-preview-full')), findsNothing);
    });
  });
}
