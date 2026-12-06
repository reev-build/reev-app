import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, Material;
import 'package:reev_composer/src/context_breakdown_panel.dart';
import 'package:reev_design/reev_design.dart';

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Material(child: Center(child: SizedBox(width: 260, child: child))),
    );

/// The reference's seven sources, in its order, built the way the app builds
/// them: from the hub's keys, with no hand-written labels.
const sevenSources = <String>[
  'system',
  'tools',
  'memoryInstructions',
  'summary',
  'messages',
  'meta_user_context',
  'tool_prompt',
];

List<ContextBreakdownRowView> rowsFromKeys(List<String> keys,
        {Map<String, int?> tokens = const {}}) =>
    [
      for (final k in keys)
        ContextBreakdownRowView.humanized(k, tokens: tokens[k]),
    ];

Widget panel({
  required List<ContextBreakdownRowView> rows,
  bool loading = false,
  bool failed = false,
}) =>
    ContextBreakdownPanel(
      rows: rows,
      unavailableLabel: 'unavailable',
      failedLabel: 'breakdown unavailable',
      estimateLabel: 'estimated over the assembled request',
      loading: loading,
      failed: failed,
    );

/// A wire identifier on screen: `memoryInstructions` (camelCase) or
/// `meta_user_context` (snake_case). This is the shape that reads as a label to
/// a reviewer and as gibberish to a user, so the panel must never render one.
final identifierShape = RegExp(
  r'^([a-z][a-zA-Z0-9]*[A-Z][a-zA-Z0-9]*|[a-z0-9]+(?:_[a-z0-9]+)+)$',
);

List<String> renderedTexts(WidgetTester t) => [
      for (final w in t.widgetList<Text>(find.byType(Text)))
        if (w.data != null) w.data!,
    ];

void main() {
  testWidgets('a row with no number reads unavailable, a sent zero stays zero',
      (t) async {
    await t.pumpWidget(host(panel(rows: rowsFromKeys(
      const ['messages', 'summary', 'system'],
      tokens: const {'messages': 3300, 'summary': 0},
    ))));
    expect(find.text('3.3K'), findsOneWidget);
    expect(find.text('0'), findsOneWidget);
    expect(find.text('unavailable'), findsOneWidget);
    expect(find.byKey(const ValueKey('context-breakdown-estimate-note')),
        findsOneWidget);
  });

  testWidgets('no rendered string is a source identifier', (t) async {
    await t.pumpWidget(host(panel(rows: rowsFromKeys(sevenSources, tokens: const {
      'system': 1500,
      'tools': 7000,
      'memoryInstructions': 900,
      'summary': 0,
      'messages': 3300,
    }))));
    final texts = renderedTexts(t);
    expect(texts, contains('Memory instructions'));
    expect(texts, contains('Meta user context'));
    expect(texts, contains('Tool prompt'));
    for (final text in texts) {
      expect(identifierShape.hasMatch(text), isFalse,
          reason: 'the panel rendered the identifier "$text"');
    }
  });

  test('an unknown key still reads as words, not as the key', () {
    expect(contextBreakdownLabel('memoryInstructions'), 'Memory instructions');
    expect(contextBreakdownLabel('meta_user_context'), 'Meta user context');
    expect(contextBreakdownLabel('brandNew_source'), 'Brand new source');
    expect(contextBreakdownLabel('system'), 'System');
    for (final key in [...sevenSources, 'brandNew_source', 'x_y_z']) {
      expect(identifierShape.hasMatch(contextBreakdownLabel(key)), isFalse,
          reason: 'the humanized label for "$key" is still an identifier');
    }
  });

  testWidgets('a failed fetch is one line, never a list of zeroes', (t) async {
    await t.pumpWidget(host(panel(rows: const [], failed: true)));
    expect(find.text('breakdown unavailable'), findsOneWidget);
    expect(find.byKey(const ValueKey('context-breakdown')), findsNothing);
    expect(find.text('0'), findsNothing);
  });

  testWidgets('the slot loads on open, and a null answer is the failed state',
      (t) async {
    var calls = 0;
    await t.pumpWidget(host(ContextBreakdownSlot(
      load: () async {
        calls++;
        return null;
      },
      unavailableLabel: 'unavailable',
      failedLabel: 'breakdown unavailable',
      estimateLabel: 'estimated over the assembled request',
    )));
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('breakdown unavailable'), findsOneWidget);
  });

  testWidgets('frames: the three states a user actually hits', (t) async {
    t.view.physicalSize = const Size(320, 220);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    for (final entry in {
      'ok': panel(rows: rowsFromKeys(sevenSources, tokens: const {
        'system': 1500,
        'tools': 7000,
        'memoryInstructions': 900,
        'summary': 0,
        'messages': 3300,
      })),
      'failed': panel(rows: const [], failed: true),
      'nohub': panel(rows: const [], failed: true),
    }.entries) {
      await t.pumpWidget(host(entry.value));
      await t.pumpAndSettle();
      await expectLater(find.byType(MaterialApp),
          matchesGoldenFile('goldens/cb_${entry.key}_320_dark.png'));
    }
  });
}
