import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

Widget app(Widget child, {bool rtl = false}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      locale: Locale(rtl ? 'ar' : 'en'),
      builder: (context, c) => MediaQuery(
        data: MediaQuery.of(context).copyWith(disableAnimations: true),
        child: Directionality(
          textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
          child: c!,
        ),
      ),
      home: Scaffold(
        body: Align(
          alignment: Alignment.topCenter,
          child: SizedBox(width: 390, child: SingleChildScrollView(child: child)),
        ),
      ),
    );

RowMap row(String status, {String input = '', Object? output, String? error}) => {
      'rowId': 7,
      'kind': 'toolCall',
      'toolName': 'WebFetch',
      'toolCallId': 'c1',
      'status': status,
      'inputText': input,
      if (output != null) 'output': output,
      if (error != null) 'error': {'code': 'E', 'message': error},
    };


/// A finished tool card starts collapsed; open it the way a reader would.
Future<void> open(WidgetTester t) async {
  await t.tap(find.text('WebFetch'));
  await t.pump();
}

/// d208: the fallback tool card's detail body follows the reference's
/// ToolInput / ToolOutput (ai-elements/tool.tsx:117-170): an uppercase label
/// over a rounded scrollable panel, JSON pretty-printed, and on failure only
/// the error - never the structured output as well.
void main() {
  testWidgets('a running tool opens on Parameters and Result', (t) async {
    await t.pumpWidget(app(ReevToolCallRow(
      view: ToolCallView(row('running', input: '{"url":"https://x.dev"}', output: 'ok')),
    )));
    await t.pump();
    expect(find.text('PARAMETERS'), findsOneWidget);
    expect(find.text('RESULT'), findsOneWidget);
    // Pretty-printed, not the raw one-line JSON.
    expect(find.textContaining('"url": "https://x.dev"'), findsOneWidget);
    expect(find.byKey(const Key('tool-detail-panel')), findsNWidgets(2));
  });

  testWidgets('a failed tool shows Error and hides the output', (t) async {
    await t.pumpWidget(app(ReevToolCallRow(
      view: ToolCallView(row('error',
          input: '{"url":"https://x.dev"}',
          output: 'structured result that must not be shown',
          error: 'HTTP 403')),
    )));
    await t.pump();
    await open(t);
    expect(find.text('ERROR'), findsOneWidget);
    expect(find.text('RESULT'), findsNothing);
    expect(find.text('HTTP 403'), findsOneWidget);
    expect(find.textContaining('structured result'), findsNothing);
  });

  testWidgets('a long result is capped at 240dp, not printed in full', (t) async {
    final long = List.generate(80, (i) => 'line $i of the output').join('\n');
    await t.pumpWidget(app(ReevToolCallRow(
      view: ToolCallView(row('success', input: '{"q":"x"}', output: long)),
    )));
    await t.pump();
    await open(t);
    final panels = find.byKey(const Key('tool-detail-panel'));
    expect(t.getSize(panels.last).height, lessThanOrEqualTo(280),
        reason: 'reference max-h-60 (240dp) plus the control row');
  });

  testWidgets('the panel carries copy and wrap controls', (t) async {
    await t.pumpWidget(app(ReevToolCallRow(
      view: ToolCallView(row('success', input: '{"q":"x"}', output: 'ok')),
    )));
    await t.pump();
    await open(t);
    expect(find.bySemanticsLabel('Copy'), findsNWidgets(2));
    expect(find.bySemanticsLabel('Toggle line wrapping'), findsNWidgets(2));
  });

  testWidgets('Arabic labels', (t) async {
    await t.pumpWidget(app(
      ReevToolCallRow(
        view: ToolCallView(row('success', input: '{"q":"x"}', output: 'ok')),
      ),
      rtl: true,
    ));
    await t.pump();
    await open(t);
    expect(find.text('المعاملات'), findsOneWidget);
    expect(find.text('النتيجة'), findsOneWidget);
  });

  testWidgets('no input: no Parameters block', (t) async {
    await t.pumpWidget(app(ReevToolCallRow(
      view: ToolCallView(row('success', output: 'ok')),
    )));
    await t.pump();
    await open(t);
    expect(find.text('PARAMETERS'), findsNothing);
    expect(find.text('RESULT'), findsOneWidget);
  });
}
