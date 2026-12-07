import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'support/strings.dart';
import 'test_fonts.dart';

// The tool row is one line carrying the name and the data together, with no
// vertical padding of its own, and it expands and collapses without moving the
// row it was tapped on. Reference measurements: ToolSummaryRow.tsx:182 @82a618d4,209,229
// is a single inline flex line (14px text, 8px gaps, no py); the only spacing
// between rows is the group container's gap (ConversationTurnGroup.tsx:458 @82a618d4).
//
// These assertions are the ones Ahmed's report needs: "the name and the data on
// one line", "no empty gaps between rows", "the collapse should not jump".

ToolCallRow call(String status) => ToolCallRow.fromJson({
      'toolCallId': 'call-1',
      'toolName': 'Bash',
      'status': status,
      'input': {'command': 'ls -la'},
      'output': {'text': 'a\nb'},
    });

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  final en = stringsFor('en');

  Widget host(Widget child, {bool reduceMotion = false}) => MaterialApp(
        theme: ReevTheme.zaiLight(),
        home: MediaQuery(
          data: MediaQueryData(disableAnimations: reduceMotion),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Scaffold(
              body: SizedBox(
                width: 360,
                child: SingleChildScrollView(child: child),
              ),
            ),
          ),
        ),
      );

  // A body-bearing card opens by default now, so the header's height is
  // measured with the card closed: the invariant is that the header is one
  // 14px line in both states, not that the card never shows a body.
  testWidgets('a running call and the same call finished are one header line of '
      'the same height', (t) async {
    await t.pumpWidget(host(ToolCard(
        id: 'a', spec: reg.build(call('running'), ctx), l10n: en)));
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.text('Running'));
    // The running card shimmers forever, so settle never returns.
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final running = t.getSize(find.byType(ToolCard)).height;

    // Dispose the running card first: the same widget slot would carry the
    // collapsed state over, and this test is about what each state does on its
    // own default.
    await t.pumpWidget(host(const SizedBox()));
    await t.pumpWidget(host(ToolCard(
        id: 'a', spec: reg.build(call('success'), ctx), l10n: en)));
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.text('Terminal'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final done = t.getSize(find.byType(ToolCard)).height;

    expect(done, lessThanOrEqualTo(28.5),
        reason: 'one 14px line and no added vertical space, got $done');
    expect(running, done,
        reason: 'the running card must not be taller than the finished one '
            '(it used to carry a second header line of 40px): '
            'running $running, done $done');
  });

  testWidgets('a finished call that has output opens itself', (t) async {
    await t.pumpWidget(host(ToolCard(
        id: 'a', spec: reg.build(call('success'), ctx), l10n: en)));
    await t.pump(const Duration(milliseconds: 400));
    expect(find.text('a\nb'), findsOneWidget,
        reason: 'the owner could not see inside a tool row; a row with a body '
            'shows it without being asked');
    expect(t.getSize(find.byType(ToolCard)).height, greaterThan(28.5));
  });

  testWidgets('Read and Search stay closed', (t) async {
    final read = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 'r1',
          'toolName': 'Read',
          'status': 'success',
          'input': {'file_path': '/w/lib/a.dart'},
        }),
        ctx);
    expect(read.hasBody, isFalse);
    expect(read.collapseByDefault, isTrue);
    final search = reg.build(
        ToolCallRow.fromJson({
          'toolCallId': 's1',
          'toolName': 'Grep',
          'status': 'success',
          'input': {'pattern': 'needle'},
        }),
        ctx);
    expect(search.collapseByDefault, isTrue);
  });

  testWidgets('the tool name and its data share one line', (t) async {
    // A running call is the case Ahmed saw: the row's name word and the call's
    // own data were on two lines, because a running card drew a second header
    // line above the summary row.
    final spec = reg.build(call('running'), ctx);
    await t.pumpWidget(host(ToolCard(id: 'a', spec: spec, l10n: en)));
    await t.pump(const Duration(milliseconds: 400));
    // Open by default: the command is repeated in the body, so the header's
    // copy is the one that has to stay on the header line. Collapse first.
    await t.tap(find.text('Running'));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(spec.kindLabel, 'Running');
    expect(spec.secondaryText, 'ls -la');
    final name = t.getCenter(find.text(spec.kindLabel)).dy;
    final data = t.getCenter(find.text(spec.secondaryText!)).dy;
    expect((name - data).abs(), lessThan(1.0),
        reason: 'name at $name, data at $data: the data sits on a line below '
            'the name instead of beside it');
  });

  testWidgets('consecutive rows have no dead space between them', (t) async {
    await t.pumpWidget(host(Column(children: [
      ToolCard(id: 'a', spec: reg.build(call('success'), ctx), l10n: en),
      ToolCard(id: 'b', spec: reg.build(call('success'), ctx), l10n: en),
    ])));
    await t.pump(const Duration(milliseconds: 400));
    final cards = find.byType(ToolCard);
    final firstBottom = t.getBottomLeft(cards.at(0)).dy;
    final secondTop = t.getTopLeft(cards.at(1)).dy;
    expect(secondTop - firstBottom, lessThan(0.5),
        reason: 'rows must sit edge to edge; the group container owns the '
            'spacing, the row owns none. Gap was ${secondTop - firstBottom}');
  });

  testWidgets('expanding leaves the tapped row exactly where it was',
      (t) async {
    await t.pumpWidget(host(Column(children: [
      ToolCard(id: 'a', spec: reg.build(call('success'), ctx), l10n: en),
      ToolCard(id: 'b', spec: reg.build(call('success'), ctx), l10n: en),
    ])));
    await t.pump(const Duration(milliseconds: 400));
    // The card arrives open; close it first so the measurement is an expand
    // and not a no-op tap.
    await t.tap(find.text('Terminal').first);
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final closed = t.getSize(find.byType(ToolCard).at(0)).height;
    expect(closed, lessThan(28.5), reason: 'the first tap must close the row');
    final before = t.getTopLeft(find.byType(ToolCard).at(0)).dy;
    await t.tap(find.text('Terminal').first);
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    final after = t.getTopLeft(find.byType(ToolCard).at(0)).dy;
    expect(after, before,
        reason: 'the row jumped by ${after - before}px on expand');
  });

  testWidgets('a reduced-motion user can still expand and collapse a row',
      (t) async {
    await t.pumpWidget(host(
        ToolCard(id: 'a', spec: reg.build(call('success'), ctx), l10n: en),
        reduceMotion: true));
    await t.pumpAndSettle();
    await t.tap(find.text('Terminal'));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull,
        reason: 'a zero-duration AnimatedSize throws during its own layout');
    await t.tap(find.text('Terminal'));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });
}
