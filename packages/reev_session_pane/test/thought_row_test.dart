// Reasoning row (reference components/ai-elements/reasoning.tsx): collapsed by
// default, rolling tail while streaming, 240px capped scroll box when open,
// content kept mounted after first open.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_session_pane/src/widgets/thought_row.dart';

Widget _host(ReasoningRow row) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: Align(
          alignment: Alignment.topLeft,
          child: SizedBox(width: 360, child: ThoughtRow(row: row)),
        ),
      ),
    );

final _long = List.generate(60, (i) => 'line $i of a long thought').join('\n');

void main() {
  test('tail is the last non-empty line, trimmed', () {
    expect(thoughtTailLine('a\n  b  \n\n'), 'b');
    expect(thoughtTailLine('\n \n'), isNull);
    expect(thoughtTailLine('one\r\ntwo\r\n'), 'two');
  });

  testWidgets('open box is capped at 240px and scrolls', (t) async {
    await t.pumpWidget(_host(ReasoningRow('r1', text: _long, durationMs: 4000)));
    expect(find.text('Thought'), findsOneWidget);
    expect(find.text('·  4 seconds'), findsOneWidget);
    await t.tap(find.byKey(const Key('thought-row')));
    await t.pump(const Duration(milliseconds: 100));
    final h = t.getSize(find.byKey(const Key('thought-scroll'))).height;
    expect(h, kThoughtMaxHeight, reason: 'max-h-60');
  });

  testWidgets('streaming and collapsed: Thinking + rolling tail', (t) async {
    await t.pumpWidget(_host(
        const ReasoningRow('r1', text: 'first\nsecond line', streaming: true)));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('Thinking'), findsOneWidget);
    expect(find.text('Thought'), findsNothing);
    expect(find.text('second line'), findsOneWidget);
    expect(find.text('first'), findsNothing);
  });

  testWidgets('streaming with no text renders nothing', (t) async {
    await t.pumpWidget(_host(const ReasoningRow('r1', text: '', streaming: true)));
    expect(find.byKey(const Key('thought-row')), findsNothing);
  });

  testWidgets('duration rounds up, minimum 1 second', (t) async {
    await t.pumpWidget(_host(const ReasoningRow('r1', text: 'x', durationMs: 200)));
    expect(find.text('·  1 second'), findsOneWidget);
    await t.pumpWidget(_host(const ReasoningRow('r1', text: 'x', durationMs: 2100)));
    expect(find.text('·  3 seconds'), findsOneWidget);
    await t.pumpWidget(_host(const ReasoningRow('r1', text: 'x')));
    expect(find.text('·  a few seconds'), findsOneWidget);
  });

  testWidgets('text stays mounted after the first close', (t) async {
    await t.pumpWidget(_host(const ReasoningRow('r1', text: 'body text', durationMs: 1000)));
    expect(find.text('body text', skipOffstage: false), findsNothing,
        reason: 'not mounted before first open');
    await t.tap(find.byKey(const Key('thought-row')));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('body text'), findsOneWidget);
    await t.tap(find.byKey(const Key('thought-row')));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('body text'), findsNothing, reason: 'hidden');
    expect(find.text('body text', skipOffstage: false), findsOneWidget,
        reason: 'still mounted');
  });
}
