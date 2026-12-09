import 'dart:convert';
import 'dart:io';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'package:reev_design/reev_design.dart';
import 'test_fonts.dart';
import 'support/strings.dart';

Map<String, ToolCallRow> load() {
  final m = jsonDecode(File('test/fixtures/rows.json').readAsStringSync())
      as Map<String, dynamic>;
  return m.map((k, v) =>
      MapEntry(k, ToolCallRow.fromJson((v as Map).cast<String, Object?>())));
}

Widget host(Widget child,
        {TextDirection dir = TextDirection.ltr, double w = 360}) =>
    MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Directionality(
        textDirection: dir,
        child: Scaffold(
            body:
                SizedBox(width: w, child: SingleChildScrollView(child: child))),
      ),
    );

void main() {
  extraTests();
  setUpAll(loadTestFonts);
  final rows = load();
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws');
  const arCtx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('ar'));

  testWidgets('every fixture renders without exceptions at phone width',
      (t) async {
    for (final e in rows.entries) {
      await t
          .pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: e.key, spec: reg.build(e.value, ctx))));
      expect(tester(t), isNull, reason: e.key);
      expect(find.byType(ToolCard), findsOneWidget);
    }
  });

  testWidgets('bash card shows its summary; a tap toggles the body',
      (t) async {
    await t.pumpWidget(
        host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(rows['bash_ok']!, ctx))));
    // Closed: the summary row carries the kind label and the command.
    expect(find.text('ls -la'), findsOneWidget);
    expect(find.text('a\nb'), findsNothing);
    await t.tap(find.text('Terminal'));
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsOneWidget);
    expect(find.text('ls -la'), findsOneWidget,
        reason: 'the header copy goes while the card is open '
            '(hideSecondaryWhenOpen), and the body carries the command line');
    await t.tap(find.text('Terminal'));
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsNothing);
    expect(find.text('ls -la'), findsOneWidget);
  });

  testWidgets('todo card opens on a tap and never truncates long text',
      (t) async {
    await t.pumpWidget(
        host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(rows['todo']!, ctx)), w: 300));
    await t.pumpAndSettle();
    // Closed, only the header carries the line.
    expect(find.textContaining('must never be truncated'), findsOneWidget);
    await t.tap(find.textContaining('Todo'));
    await t.pumpAndSettle();
    final full = find.textContaining('must never be truncated');
    expect(full, findsNWidgets(2)); // header (truncated) + body (wrapped)
    final w = t.widget<Text>(full.last);
    expect(w.overflow, isNull);
    expect(w.maxLines, isNull);
  });

  testWidgets('failed card shows error text', (t) async {
    await t.pumpWidget(
        host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(rows['unknown']!, ctx))));
    await t.pumpAndSettle();
    // DELIBERATE DEPARTURE (user ruling, 2026-12-06) from the reference
    // (ToolLayout.tsx:241-290 @82a618d4), where the card was not force-opened and the
    // error sat behind the 'Failed' word. A failed card now opens by itself:
    // a row that says only "Failed" gave the reader nothing to act on.
    expect(find.text('Failed'), findsOneWidget);
    expect(find.text('it broke'), findsOneWidget);
  });

  testWidgets('edit card shows diff lines and +/- count', (t) async {
    await t.pumpWidget(
        host(ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(rows['edit']!, ctx))));
    expect(find.text('+2 -1'), findsOneWidget);
    // The diff is the body, so it is one tap away. The rows are spans now, and
    // the +/- marker is the row's kind, not part of the text.
    await t.tap(find.textContaining('Edit'));
    await t.pumpAndSettle();
    expect(find.text('new1'), findsOneWidget);
    expect(find.text('old'), findsOneWidget);
  });

  testWidgets('RTL Arabic: label localized, command stays LTR', (t) async {
    await t.pumpWidget(host(
        ToolCard(l10n: stringsFor('en'), id: 'a', spec: reg.build(rows['bash_ok']!, arCtx)),
        dir: TextDirection.rtl));
    expect(find.text('الطرفية'), findsOneWidget);
    // Opened, the command is in the header and in the body: both stay left to
    // right.
    await t.tap(find.text('الطرفية'));
    await t.pumpAndSettle();
    final cmds = find.text('ls -la');
    expect(cmds, findsWidgets);
    for (final e in cmds.evaluate()) {
      // The header sets the direction on the Text; the body inherits it from
      // the Directionality the panel wraps itself in. Both have to resolve to
      // left-to-right.
      expect(Directionality.of(e), TextDirection.ltr);
    }
  });

  testWidgets('long output is capped with show more', (t) async {
    final big = 'x' * 20000;
    final row = ToolCallRow(
        toolCallId: 'b',
        toolName: 'Bash',
        status: ToolRowStatus.success,
        input: {'command': 'cat big'},
        outputText: big);
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), id: 'b', spec: reg.build(row, ctx))));
    await t.tap(find.text('cat big'));
    await t.pumpAndSettle();
    final tx = t.widget<Text>(find.textContaining('xxxx'));
    expect(tx.data!.length, lessThanOrEqualTo(kPreviewChars));
  });

  testWidgets('group card renders and expands children, keys stable',
      (t) async {
    final list = [
      ToolCallRow(
          toolCallId: 'r1',
          toolName: 'Read',
          status: ToolRowStatus.success,
          input: {'file_path': '/ws/a.ts'}),
      ToolCallRow(
          toolCallId: 'r2',
          toolName: 'Grep',
          status: ToolRowStatus.success,
          input: {'pattern': 'foo'}),
    ];
    final store = OpenStateStore();
    await t.pumpWidget(
        host(ToolRowList(rows: list, registry: reg, ctx: ctx, store: store)));
    expect(find.text('Explore'), findsOneWidget);
    // Closed, so its children are behind the header tap.
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsNothing);
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsOneWidget);
    expect(find.text('foo'), findsOneWidget);
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsNothing);
  });

  testWidgets('agent summary action fires with child id', (t) async {
    String? got;
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
        id: 'a',
        spec: reg.build(rows['agent_done']!, ctx),
        onSummaryAction: (id) => got = id)));
    await t.tap(find.text('Explore'));
    expect(got, 't8');
  });

  testWidgets('dark theme golden-ish smoke', (t) async {
    await t.pumpWidget(MaterialApp(
        theme: ReevTheme.zaiDark(),
        home: Scaffold(
            body: SingleChildScrollView(
                child: ToolRowList(
                    rows: rows.values.toList(), registry: reg, ctx: ctx)))));
    expect(tester(t), isNull);
  });

  testWidgets('golden: light card list', (t) async {
    await t.binding.setSurfaceSize(const Size(380, 700));
    await t.pumpWidget(RepaintBoundary(
        key: const ValueKey('g'),
        child: host(
            ToolRowList(rows: [
              rows['bash_ok']!,
              rows['edit']!,
              rows['todo']!,
              rows['unknown']!
            ], registry: reg, ctx: ctx),
            w: 380)));
    await t.pumpAndSettle();
    await expectLater(find.byKey(const ValueKey('g')),
        matchesGoldenFile('goldens/cards_light.png'));
  });

  for (final dark in [false, true]) {
    testWidgets('golden: expanded cards ${dark ? 'dark' : 'light'}', (t) async {
      t.view.physicalSize = const Size(800, 1500);
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final keys = ['bash_ok', 'bash_fail', 'read', 'edit', 'todo', 'unknown'];
      await t.pumpWidget(MaterialApp(
          theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
          home: Scaffold(
              body: SingleChildScrollView(
                  padding: const EdgeInsets.all(16),
                  child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                    for (final k in keys)
                      ToolCard(l10n: stringsFor('en'), 
                          key: ValueKey(k),
                          id: k,
                          spec: reg.build(rows[k]!, ctx))
                  ])))));
      for (final k in ['bash_ok', 'bash_fail', 'edit', 'todo']) {
        final s = reg.build(rows[k]!, ctx);
        await t.tap(find.descendant(
            of: find.byKey(ValueKey(k)), matching: find.text(s.kindLabel)));
        await t.pumpAndSettle();
      }
      await expectLater(find.byType(Scaffold),
          matchesGoldenFile('goldens/cards_expanded_${dark ? 'dark' : 'light'}.png'));
    });
  }
}

void extraTests() {
  final rows = load();
  final reg = ToolRendererRegistry();
  const ctx = ToolContext(workspacePath: '/ws', l10n: ToolStrings('en'));
  ToolCallRow mk(String id, String name, Map<String, Object?> input,
          [ToolRowStatus s = ToolRowStatus.success]) =>
      ToolCallRow(toolCallId: id, toolName: name, status: s, input: input);

  test('explore summary buckets like the original', () {
    final s = exploreSummary([
      mk('1', 'Read', {'file_path': '/ws/a'}),
      mk('2', 'Read', {'file_path': '/ws/b'}),
      mk('3', 'Grep', {'pattern': 'x'}),
      mk('4', 'WebFetch', {'url': 'https://a.b'}),
    ], const ToolStrings('en'));
    expect(s, '1 fetch, 1 search, 2 files');
  });

  test('web fetch / agent: not toggleable', () {
    final f = reg.build(mk('f', 'WebFetch', {'url': ' https://a.b '}), ctx);
    expect(f.canToggle, false);
    expect(f.primaryText, 'https://a.b');
    final a = reg.build(mk('a', 'Agent', {'description': 'd', 'subagent_type': 'x'}), ctx);
    expect(a.kindLabel, 'SubAgent');
    expect(a.hasBody, false);
  });

  testWidgets('ToolRowList wraps in TurnGroupHeader and group expands',
      (t) async {
    final list = [
      mk('r1', 'Read', {'file_path': '/ws/a.ts'}),
      mk('r2', 'Grep', {'pattern': 'foo'}),
    ];
    await t.pumpWidget(host(ToolRowList(
        rows: list,
        registry: reg,
        ctx: ctx,
        turn: const TurnInfo(TurnState.worked, duration: Duration(seconds: 62)),
        ), w: 380));
    expect(find.textContaining('Worked for 1 m 2 s'), findsOneWidget);
    expect(find.text('Explore'), findsNothing);
    await t.tap(find.textContaining('Worked for 1 m 2 s'));
    await t.pumpAndSettle();
    expect(find.text('Explore'), findsOneWidget);
    expect(find.text('1 search, 1 file'), findsOneWidget);
    // The explore group is closed like every other card, so the tap opens it.
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsNothing);
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsOneWidget);
  });

  testWidgets('golden: turn group + explore + agent/fetch', (t) async {
    await t.binding.setSurfaceSize(const Size(380, 420));
    addTearDown(() => t.binding.setSurfaceSize(null));
    final list = [
      mk('r1', 'Read', {'file_path': '/ws/src/a.ts'}),
      mk('r2', 'Grep', {'pattern': 'foo'}),
      mk('w', 'WebFetch', {'url': 'https://example.com/docs'}),
      mk('a', 'Agent', {'description': 'Audit the repo', 'subagent_type': 'explorer'}),
    ];
    await t.pumpWidget(RepaintBoundary(
        key: const ValueKey('g2'),
        child: host(
            ToolRowList(
                rows: list,
                registry: reg,
                ctx: ctx,
                turn: const TurnInfo(TurnState.worked,
                    duration: Duration(seconds: 102), defaultOpen: false)),
            w: 380)));
    await t.tap(find.textContaining('Worked for 1 m 42 s'));
    await t.pumpAndSettle();
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    await expectLater(find.byKey(const ValueKey('g2')),
        matchesGoldenFile('goldens/turn_explore_group.png'));
  });

  testWidgets('running kind label shimmers without exceptions', (t) async {
    await t.pumpWidget(host(ToolCard(l10n: stringsFor('en'), 
        id: 'x',
        spec: reg.build(mk('x', 'Bash', {'command': 'sleep 1'}, ToolRowStatus.running), ctx))));
    await t.pump(const Duration(milliseconds: 700));
    expect(find.byType(ShaderMask), findsWidgets);
    expect(t.takeException(), isNull);
    await t.pumpWidget(const SizedBox());
  });
}

Object? tester(WidgetTester t) => t.takeException();
