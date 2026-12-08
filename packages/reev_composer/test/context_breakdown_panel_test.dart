import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, Material;
import 'package:reev_composer/l10n.dart' show contextSourceLabelFrom;
import 'package:reev_composer/reev_composer.dart' show composerLabelsFrom;
import 'package:reev_composer/src/context_breakdown_panel.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Material(child: Center(child: SizedBox(width: 260, child: child))),
    );

/// The reference's seven sources, in its order, built the way the app builds
/// them: from the hub's keys, labelled by the catalog through the same function
/// the call site uses (contextSourceLabelFrom).
const sevenSources = <String>[
  'system',
  'tools',
  'memoryInstructions',
  'summary',
  'messages',
  'meta_user_context',
  'tool_prompt',
];

final l = lookupReevL10n(const Locale('en'));

List<ContextBreakdownRowView> rowsFromKeys(List<String> keys,
        {Map<String, int?> tokens = const {}}) =>
    [
      for (final k in keys)
        ContextBreakdownRowView(
          key: k,
          label: contextSourceLabelFrom(l, k),
          tokens: tokens[k],
        ),
    ];

/// The panel's three fallback labels, taken from the same bundle the app
/// passes (`composerLabelsFrom`), not re-typed here.
final _labels = composerLabelsFrom(l);

Widget panel({
  required List<ContextBreakdownRowView> rows,
  bool loading = false,
  bool failed = false,
}) =>
    ContextBreakdownPanel(
      rows: rows,
      unavailableLabel: _labels.contextBreakdownUnavailable,
      failedLabel: _labels.contextBreakdownFailed,
      estimateLabel: _labels.contextBreakdownEstimate,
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

/// A percent row's drawn text, with the isolate marks removed: the label is one
/// isolated run (percentRun) so an Arabic paragraph cannot move the sign, and
/// the marks do not show on screen.
Finder shareLabel(String value) => find.byWidgetPredicate(
    (w) => w is Text && w.data != null && stripIsolates(w.data!) == value);

void main() {
  testWidgets('a row with no number reads not counted, a sent zero stays zero',
      (t) async {
    await t.pumpWidget(host(panel(rows: rowsFromKeys(
      const ['messages', 'summary', 'system'],
      tokens: const {'messages': 3300, 'summary': 0, 'system': 3300},
    ))));
    // Two measured sources of 3300 and one the hub reported as 0: half the
    // measured breakdown each, and the reported zero is a zero share, not a
    // blank.
    expect(shareLabel('50%'), findsNWidgets(2));
    expect(shareLabel('0%'), findsOneWidget);
    expect(find.text(_labels.contextBreakdownUnavailable), findsNothing);
    expect(find.byKey(const ValueKey('context-breakdown-estimate-note')),
        findsOneWidget);
  });

  testWidgets('a share is of the measured sources, and the reference shape holds',
      (t) async {
    await t.pumpWidget(host(panel(rows: rowsFromKeys(sevenSources, tokens: const {
      'system': 1500,
      'tools': 7000,
      'memoryInstructions': 900,
      'summary': 0,
      'messages': 3300,
    }))));
    // 12700 measured tokens. Shares are computed from what was measured, like
    // the reference (contextUsage.tsx:186-192), not from the context window:
    // a share of the window would be a second claim about the same number.
    expect(shareLabel('11.8%'), findsOneWidget); // system 1500
    expect(shareLabel('55.1%'), findsOneWidget); // tools 7000
    expect(shareLabel('7.1%'), findsOneWidget); // memory 900
    expect(shareLabel('0%'), findsOneWidget); // summary, reported 0
    expect(shareLabel('26%'), findsOneWidget); // messages 3300
    expect(find.text(_labels.contextBreakdownUnavailable), findsNWidgets(2));
  });

  testWidgets('a measured source draws a filled swatch, an unmeasured one hollow',
      (t) async {
    await t.pumpWidget(host(panel(rows: rowsFromKeys(sevenSources, tokens: const {
      'system': 1500,
      'messages': 3300,
    }))));
    BoxDecoration swatch(String key) => t
        .widget<Container>(find.byKey(ValueKey('context-breakdown-swatch-$key')))
        .decoration! as BoxDecoration;
    expect(swatch('system').color, isNot(const Color(0x00000000)));
    expect(swatch('messages').color, isNot(const Color(0x00000000)));
    expect(swatch('tool_prompt').color, const Color(0x00000000),
        reason: 'nothing was measured for it, so the swatch stays hollow');
    // The tones differ per source, so the rows read as a key rather than a list.
    expect(swatch('system').color, isNot(swatch('messages').color));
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
    // The catalog's names, which is what the call site passes - not the
    // humanizer's words for the same keys.
    expect(texts, contains(l.chatContextUsageBreakdownMemoryInstructions));
    expect(texts, contains(l.chatContextUsageBreakdownMetaUserContext));
    expect(texts, contains(l.chatContextUsageBreakdownToolPrompt));
    for (final text in texts) {
      expect(identifierShape.hasMatch(text), isFalse,
          reason: 'the panel rendered the identifier "$text"');
    }
  });

  // The fallback is real for a source the catalog has not named yet, so it
  // keeps its own case rather than being deleted with the path it replaced.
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

  testWidgets('a source the catalog has not named draws its fallback words',
      (t) async {
    await t.pumpWidget(host(panel(rows: rowsFromKeys(const ['brandNew_source']))));
    final texts = renderedTexts(t);
    expect(texts, contains('Brand new source'),
        reason: 'the fallback is words, not the wire id');
    for (final text in texts) {
      expect(identifierShape.hasMatch(text), isFalse,
          reason: 'the panel rendered the identifier "$text"');
    }
  });

  test('a share of nothing has no denominator and prints none', () {
    // One isolated run, like cacheHitRateLabel: see percentRun.
    expect(stripIsolates(breakdownShareLabel(3000, 12700)!), '23.6%');
    expect(stripIsolates(breakdownShareLabel(0, 12700)!), '0%');
    expect(stripIsolates(breakdownShareLabel(1, 3)!), '33.3%');
    expect(breakdownShareLabel(5, 0), isNull,
        reason: 'nothing measured: no share exists to print');
  });

  testWidgets('a failed fetch is one line, never a list of zeroes', (t) async {
    await t.pumpWidget(host(panel(rows: const [], failed: true)));
    expect(find.text(_labels.contextBreakdownFailed), findsOneWidget);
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
      unavailableLabel: _labels.contextBreakdownUnavailable,
      failedLabel: _labels.contextBreakdownFailed,
      estimateLabel: _labels.contextBreakdownEstimate,
    )));
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(find.text(_labels.contextBreakdownFailed), findsOneWidget);
  });

  // The frames below are the only place in this file that draws the app's own
  // copy. The panel takes every label as a parameter, so a fixture of its own
  // would pin strings no user ever sees: the first cut of these frames used the
  // wire-key humanizer and a hand-written footer, which is exactly the behaviour
  // this patch removes, and the golden would have kept passing while the shipped
  // words drifted. These come from the catalog, built the way session_screen
  // builds them.
  Future<Widget> catalogPanel(ReevL10n l, {bool failed = false}) async {
    final labels = composerLabelsFrom(l);
    return ContextBreakdownPanel(
      rows: [
        for (final k in sevenSources)
          ContextBreakdownRowView(
            key: k,
            label: labels.contextSourceLabel(k),
            tokens: const {
              'system': 1500,
              'tools': 7000,
              'memoryInstructions': 900,
              'summary': 0,
              'messages': 3300,
            }[k],
          ),
      ],
      unavailableLabel: labels.contextBreakdownUnavailable,
      failedLabel: labels.contextBreakdownFailed,
      estimateLabel: labels.contextBreakdownEstimate,
      failed: failed,
    );
  }

  testWidgets('frames: the three states a user actually hits', (t) async {
    t.view.physicalSize = const Size(320, 220);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final en = await ReevL10n.delegate.load(const Locale('en'));
    for (final entry in {
      'ok': await catalogPanel(en),
      'failed': await catalogPanel(en, failed: true),
      'nohub': await catalogPanel(en, failed: true),
    }.entries) {
      await t.pumpWidget(host(entry.value));
      await t.pumpAndSettle();
      await expectLater(find.byType(MaterialApp),
          matchesGoldenFile('goldens/cb_${entry.key}_320_dark.png'));
    }
  });
}
