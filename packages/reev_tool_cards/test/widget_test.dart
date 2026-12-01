import 'dart:convert';
import 'dart:io';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';
import 'package:reev_design/reev_design.dart';
import 'test_fonts.dart';

Map<String, ToolCallRow> load() {
  final m = jsonDecode(File('test/fixtures/rows.json').readAsStringSync())
      as Map<String, dynamic>;
  return m.map((k, v) =>
      MapEntry(k, ToolCallRow.fromJson((v as Map).cast<String, Object?>())));
}

Widget host(Widget child,
        {TextDirection dir = TextDirection.ltr, double w = 360}) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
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
          .pumpWidget(host(ToolCard(id: e.key, spec: reg.build(e.value, ctx))));
      expect(tester(t), isNull, reason: e.key);
      expect(find.byType(ToolCard), findsOneWidget);
    }
  });

  testWidgets('bash card expands to show output; tap toggles', (t) async {
    await t.pumpWidget(
        host(ToolCard(id: 'a', spec: reg.build(rows['bash_ok']!, ctx))));
    expect(find.text('ls -la'), findsOneWidget);
    expect(find.text('a\nb'), findsNothing);
    await t.tap(find.text('ls -la'));
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsOneWidget);
    expect(find.text('ls -la'), findsOneWidget); // now inside the panel
    await t.tap(find.text('Terminal'));
    await t.pumpAndSettle();
    expect(find.text('a\nb'), findsNothing);
  });

  testWidgets('todo is open by default and never truncates long text',
      (t) async {
    await t.pumpWidget(
        host(ToolCard(id: 'a', spec: reg.build(rows['todo']!, ctx)), w: 380));
    await t.tap(find.text('Todo'));
    await t.pumpAndSettle();
    final full = find.textContaining('must never be truncated');
    expect(full, findsNWidgets(2)); // header (truncated) + body (wrapped)
    final w = t.widget<Text>(full.last);
    expect(w.overflow, isNull);
    expect(w.maxLines, isNull);
  });

  testWidgets('failed card shows error text', (t) async {
    await t.pumpWidget(
        host(ToolCard(id: 'a', spec: reg.build(rows['unknown']!, ctx))));
    await t.pumpAndSettle();
    // original: not force-opened; 'Failed' word with error in tooltip
    expect(find.text('Failed'), findsOneWidget);
    final tip = t.widget<Tooltip>(find.byType(Tooltip));
    expect(tip.message, 'it broke');
  });

  testWidgets('edit card shows diff lines and +/- count', (t) async {
    await t.pumpWidget(
        host(ToolCard(id: 'a', spec: reg.build(rows['edit']!, ctx))));
    expect(find.text('+8 -4'), findsOneWidget);
    await t.tap(find.textContaining('counter.dart', findRichText: true));
    await t.pumpAndSettle();
    expect(find.textContaining('void increment({int by = 1})'), findsOneWidget);
    expect(find.textContaining("_count++;"), findsOneWidget);
  });

  testWidgets('RTL Arabic: label localized, command stays LTR', (t) async {
    await t.pumpWidget(host(
        ToolCard(id: 'a', spec: reg.build(rows['bash_ok']!, arCtx)),
        dir: TextDirection.rtl));
    expect(find.text('الطرفية'), findsOneWidget);
    final cmd = t.widget<Text>(find.text('ls -la'));
    expect(cmd.textDirection, TextDirection.ltr);
  });

  testWidgets('long output is capped with show more', (t) async {
    final big = 'x' * 20000;
    final row = ToolCallRow(
        toolCallId: 'b',
        toolName: 'Bash',
        status: ToolRowStatus.success,
        input: {'command': 'cat big'},
        outputText: big);
    await t.pumpWidget(host(ToolCard(id: 'b', spec: reg.build(row, ctx))));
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
    expect(find.text('a.ts'), findsNothing);
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsOneWidget);
    expect(find.textContaining('foo', findRichText: true), findsOneWidget);
  });

  testWidgets('agent summary action fires with child id', (t) async {
    String? got;
    await t.pumpWidget(host(ToolCard(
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

  for (final gw in [390.0, 412.0, 430.0])
  testWidgets('golden: light card list $gw', (t) async {
    await t.binding.setSurfaceSize(Size(gw, 700));
    await t.pumpWidget(RepaintBoundary(
        key: const ValueKey('g'),
        child: host(
            ToolRowList(rows: [
              rows['bash_ok']!,
              rows['edit']!,
              rows['todo']!,
              rows['unknown']!
            ], registry: reg, ctx: ctx),
            w: gw)));
    await t.pumpAndSettle();
    await expectLater(find.byKey(const ValueKey('g')),
        matchesGoldenFile("goldens/cards_light_${gw.toInt()}.png"));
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
                      ToolCard(
                          key: ValueKey(k),
                          id: k,
                          spec: reg.build(rows[k]!, ctx))
                  ])))));
      for (final k in ['bash_ok', 'bash_fail', 'edit', 'todo']) {
        final s = reg.build(rows[k]!, ctx);
        await t.tap(find.descendant(
            of: find.byKey(ValueKey(k)), matching: find.textContaining(s.kindLabel, findRichText: true)));
        await t.pumpAndSettle();
      }
      await expectLater(find.byType(Scaffold),
          matchesGoldenFile('goldens/cards_expanded_${dark ? 'dark' : 'light'}.png'));
    });
  }
}

void extraTests() {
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

  test('web fetch / agent: not toggleable; ask: questions body', () {
    final f = reg.build(mk('f', 'WebFetch', {'url': ' https://a.b '}), ctx);
    expect(f.canToggle, false);
    expect(f.primaryText, 'https://a.b');
    final a = reg.build(mk('a', 'Agent', {'description': 'd', 'subagent_type': 'x'}), ctx);
    expect(a.kindLabel, 'SubAgent');
    expect(a.hasBody, false);
    final q = reg.build(mk('q', 'AskUserQuestion', {'questions': [{'question': 'Why?'}]}), ctx);
    expect(q.kindLabel, 'Asked');
    expect(q.secondaryText, '1 questions');
    expect(q.questions, ['Why?']);
    final run = reg.build(mk('q', 'AskUserQuestion', {'questions': []}, ToolRowStatus.running), ctx);
    expect(run.kindLabel, 'Asking questions');
    expect(run.canToggle, false);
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
    await t.tap(find.text('Explore'));
    await t.pumpAndSettle();
    expect(find.text('a.ts'), findsOneWidget);
  });

  for (final ar in [false, true])
  for (final gw in [390.0, 412.0, 430.0])
  testWidgets('golden: turn group + explore ${ar ? 'ar' : 'en'} $gw', (t) async {
    await t.binding.setSurfaceSize(Size(gw, 460));
    addTearDown(() => t.binding.setSurfaceSize(null));
    final list = [
      mk('r1', 'Read', {'file_path': '/ws/src/a.ts'}),
      mk('r2', 'Grep', {'pattern': 'foo'}),
      mk('w', 'WebFetch', {'url': 'https://example.com/docs'}),
      mk('a', 'Agent', {'description': 'Audit the repo', 'subagent_type': 'explorer'}),
      mk('q', 'AskUserQuestion', {'questions': [{'question': 'Which package manager?'}]}),
    ];
    await t.pumpWidget(RepaintBoundary(
        key: const ValueKey('g2'),
        child: host(
            ToolRowList(
                rows: list,
                registry: reg,
                ctx: ToolContext(workspacePath: '/ws', l10n: ToolStrings(ar ? 'ar' : 'en')),
                turn: const TurnInfo(TurnState.worked,
                    duration: Duration(seconds: 102), defaultOpen: false)),
            w: gw,
            dir: ar ? TextDirection.rtl : TextDirection.ltr)));
    await t.tap(find.descendant(of: find.byType(TurnGroupHeader), matching: find.byType(InkWell)).first);
    await t.pumpAndSettle();
    await t.tap(find.text(ar ? 'استكشاف' : 'Explore'));
    await t.pumpAndSettle();
    await t.tap(find.text(ar ? 'تم السؤال' : 'Asked'));
    await t.pumpAndSettle();
    await expectLater(find.byKey(const ValueKey('g2')),
        matchesGoldenFile("goldens/turn_explore_group_${gw.toInt()}_${ar ? 'ar' : 'en'}.png"));
  });

  testWidgets('running kind label shimmers without exceptions', (t) async {
    await t.pumpWidget(host(ToolCard(
        id: 'x',
        spec: reg.build(mk('x', 'Bash', {'command': 'sleep 1'}, ToolRowStatus.running), ctx))));
    await t.pump(const Duration(milliseconds: 700));
    expect(find.byType(ShaderMask), findsWidgets);
    expect(t.takeException(), isNull);
    await t.pumpWidget(const SizedBox());
  });
}

Object? tester(WidgetTester t) => t.takeException();
