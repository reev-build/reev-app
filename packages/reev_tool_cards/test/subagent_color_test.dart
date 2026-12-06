import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart';

import 'test_fonts.dart';
import 'support/strings.dart';

Widget host(Widget child, {required ThemeData theme}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: theme,
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(
          body: Padding(padding: const EdgeInsets.all(16), child: child),
        ),
      ),
    );

ToolCallRow agentRow(String type, {String status = 'success'}) =>
    ToolCallRow.fromJson({
      'toolCallId': 'a1',
      'toolName': 'Agent',
      'status': status,
      'input': {'subagent_type': type, 'description': 'map the call sites'},
    });

Color? detailColor(WidgetTester t, String text) {
  final f = find.text(text);
  expect(f, findsOneWidget, reason: 'the card should render "$text" once');
  return t.widget<Text>(f).style?.color;
}

void main() {
  setUpAll(loadTestFonts);
  final reg = ToolRendererRegistry();

  group('colour identity', () {
    test('the cycle is the reference order, and it is load-bearing', () {
      // subagentColors.ts SUBAGENT_COLORS. The hash indexes into this list, so
      // a reorder repaints every subagent in the app without failing anything
      // else - hence the exact comparison, not a set.
      expect(subagentColorCycle, [
        'yellow',
        'red',
        'orange',
        'green',
        'cyan',
        'blue',
        'purple',
        'pink',
      ]);
    });

    test('names hash the way the reference hashes them', () {
      // Expected values computed from the reference's arithmetic
      // (hash = hash * 31 + charCode, unsigned 32-bit, mod 8) independently of
      // this implementation.
      expect(resolveSubagentColorName('explore'), 'green');
      expect(resolveSubagentColorName('general'), 'yellow');
      expect(resolveSubagentColorName('general-purpose'), 'red');
      expect(resolveSubagentColorName('code-reviewer'), 'blue');
      expect(resolveSubagentColorName('subagent'), 'blue');
      expect(resolveSubagentColorName('worker'), 'purple');
    });

    test('an empty name still gets a colour, and it is the first one', () {
      expect(resolveSubagentColorName(''), 'yellow');
    });

    test('the same name is the same colour every time', () {
      final first = resolveSubagentColorName('explore');
      for (var i = 0; i < 5; i++) {
        expect(resolveSubagentColorName('explore'), first);
      }
    });

    test('every cycle entry has a distinct light and dark shade', () {
      // A table that collapsed to one shade would still pass a "has a colour"
      // check, so compare light against dark and both against the others.
      final light = <Color>{};
      final dark = <Color>{};
      for (final name in subagentColorCycle) {
        final l = subagentTextColor(name, Brightness.light);
        final d = subagentTextColor(name, Brightness.dark);
        expect(l, isNot(d), reason: '$name must read on both grounds');
        light.add(l);
        dark.add(d);
      }
      expect(light.length, subagentColorCycle.length);
      expect(dark.length, subagentColorCycle.length);
    });

    test('the shades are Tailwind 700 on light and 300 on dark', () {
      // Two entries pinned exactly: a swapped shade or a stray alpha fails here.
      expect(
        subagentTextColor('blue', Brightness.light),
        const Color(0xFF0369A1),
      );
      expect(
        subagentTextColor('blue', Brightness.dark),
        const Color(0xFF7DD3FC),
      );
      expect(
        subagentTextColor('yellow', Brightness.light),
        const Color(0xFFB45309),
      );
      expect(
        subagentTextColor('yellow', Brightness.dark),
        const Color(0xFFFCD34D),
      );
    });

    test('a name outside the cycle falls back to grey, never to a colour', () {
      expect(
        subagentTextColor('chartreuse', Brightness.dark),
        const Color(0xFF9CA3AF),
      );
    });
  });

  group('the Agent card paints its name', () {
    testWidgets('the name is the agent\'s colour in a dark theme', (t) async {
      final spec = reg.build(
        agentRow('explore'),
        const ToolContext(workspacePath: '/ws'),
      );
      expect(spec.kindDetail, 'explore');
      expect(spec.kindDetailTint, 'green');
      late ToolCardColors captured;
      await t.pumpWidget(
        host(
          Builder(
            builder: (ctx) {
              captured = ToolCardTheme.of(ctx);
              return ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec);
            },
          ),
          theme: ReevTheme.zaiDark(),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      expect(captured.brightness, Brightness.dark);
      expect(
        detailColor(t, 'explore'),
        subagentTextColor('green', Brightness.dark),
      );
    });

    testWidgets('the name is the agent\'s colour in a light theme', (t) async {
      final spec = reg.build(
        agentRow('explore'),
        const ToolContext(workspacePath: '/ws'),
      );
      await t.pumpWidget(
        host(
          ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec),
          theme: ReevTheme.zaiLight(),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      expect(
        detailColor(t, 'explore'),
        subagentTextColor('green', Brightness.light),
      );
    });

    testWidgets('two agents do not share a colour by accident', (t) async {
      final explore = reg.build(
        agentRow('explore'),
        const ToolContext(workspacePath: '/ws'),
      );
      final general = reg.build(
        agentRow('general-purpose'),
        const ToolContext(workspacePath: '/ws'),
      );
      expect(explore.kindDetailTint, isNot(general.kindDetailTint));
      await t.pumpWidget(
        host(
          Column(
            children: [
              ToolCard(l10n: stringsFor('en'), id: 'e', spec: explore),
              ToolCard(l10n: stringsFor('en'), id: 'g', spec: general),
            ],
          ),
          theme: ReevTheme.zaiDark(),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      expect(
        detailColor(t, 'explore'),
        subagentTextColor('green', Brightness.dark),
      );
      expect(
        detailColor(t, 'general-purpose'),
        subagentTextColor('red', Brightness.dark),
      );
    });

    testWidgets('the name is mono and medium, like the reference', (t) async {
      // AgentNameText sets font-mono and font-medium: a subagent name is an
      // identifier, not prose. The colour alone left it in the body font.
      final spec = reg.build(
        agentRow('explore'),
        const ToolContext(workspacePath: '/ws'),
      );
      await t.pumpWidget(
        host(
          ToolCard(l10n: stringsFor('en'), id: 'a', spec: spec),
          theme: ReevTheme.zaiDark(),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      final style = t.widget<Text>(find.text('explore')).style!;
      // The package-qualified family resolves to packages/reev_design/monospace,
      // so compare against the same construction rather than the raw name.
      final expected = TextStyle(
          fontFamily: ReevTypography.monoFamily, package: 'reev_design');
      expect(style.fontFamily, expected.fontFamily);
      expect(style.fontWeight, FontWeight.w500);
    });

    testWidgets('a plain detail keeps the body font and weight', (t) async {
      const spec = ToolCardSpec(
        kindLabel: 'Workflow step',
        kindDetail: 'compile',
        status: CardStatus.done,
        statusLabel: 'Done',
      );
      await t.pumpWidget(
        host(
          ToolCard(l10n: stringsFor('en'), id: 'w', spec: spec),
          theme: ReevTheme.zaiDark(),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      final style = t.widget<Text>(find.text('compile')).style!;
      expect(style.fontFamily, isNot(ReevTypography.monoFamily));
      expect(style.fontWeight, isNot(FontWeight.w500));
    });

    testWidgets('a kind detail with no tint keeps the plain card colour', (
      t,
    ) async {
      // The opt-in half: the tint must not leak to every card that has a
      // detail, or the colour stops meaning "this is an agent".
      const spec = ToolCardSpec(
        kindLabel: 'Workflow step',
        kindDetail: 'compile',
        status: CardStatus.done,
        statusLabel: 'Done',
      );
      late ToolCardColors captured;
      await t.pumpWidget(
        host(
          Builder(
            builder: (ctx) {
              captured = ToolCardTheme.of(ctx);
              return ToolCard(l10n: stringsFor('en'), id: 'w', spec: spec);
            },
          ),
          theme: ReevTheme.zaiDark(),
        ),
      );
      await t.pump(const Duration(milliseconds: 50));
      expect(
        captured.brightness,
        Brightness.dark,
        reason: 'the card colours carry the ambient brightness',
      );
      expect(detailColor(t, 'compile'), captured.subtlest);
    });

    testWidgets('an incomplete type draws no name and no tint', (t) async {
      final spec = reg.build(
        agentRow('', status: 'inputStreaming'),
        const ToolContext(workspacePath: '/ws'),
      );
      expect(spec.kindDetail, isNull);
      expect(spec.kindDetailTint, isNull);
    });
  });
}
