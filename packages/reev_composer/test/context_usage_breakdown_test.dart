// The ring's popup gets its breakdown through one optional loader. Three
// things can fail silently here, and all three have been seen in this codebase:
// the panel renders but the loader is never called (a panel of nothing), the
// clamp is missing so seven rows overflow a short window, and the popup reports
// a height that disagrees with what it draws.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, Material;
import 'package:reev_composer/l10n.dart' show contextSourceLabelFrom;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart' show TaskUsage;

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Material(child: Center(child: child)),
    );

// A normal session's count is the provider's, and the wire says so. This fixture
// used to omit the label, which read as the provider caption only because nothing
// looked at it; an unlabelled count now reads as an estimate.
const _usage =
    TaskUsage(used: 42000, size: 200000, cacheHitRate: 0.9, source: 'provider');

final l = lookupReevL10n(const Locale('en'));

// Labelled the way the app labels them, through the call site's function.
ContextBreakdownRowView _row(String key, int tokens) => ContextBreakdownRowView(
      key: key,
      label: contextSourceLabelFrom(l, key),
      tokens: tokens,
    );

List<ContextBreakdownRowView> _rows() => [
      _row('system', 1200),
      _row('messages', 30000),
    ];

// No contextBreakdownUnavailable / contextBreakdownEstimated here on purpose:
// this is the one case that exercises the widget's own default label set, which
// is English by construction and stays English. The app passes catalog strings.
Widget _ring({
  required ContextBreakdownLoad? load,
  required List<String> calls,
}) =>
    ComposerContextUsage(
      usage: _usage,
      title: 'Context',
      description: 'How full the window is',
      semanticLabel: (used, total) => 'Context usage $used of $total',
      contextBreakdown: load == null
          ? null
          : () async {
              calls.add('load');
              return load();
            },
    );

void main() {
  testWidgets('no loader means no panel and no fetch', (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final calls = <String>[];
    await t.pumpWidget(host(_ring(load: null, calls: calls)));
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey('context-breakdown')), findsNothing);
    expect(calls, isEmpty);
  });

  testWidgets('opening the popup calls the loader once and draws the rows',
      (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final calls = <String>[];
    await t.pumpWidget(host(_ring(load: () async => _rows(), calls: calls)));
    expect(calls, isEmpty, reason: 'nothing is fetched before the popup opens');
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();
    expect(calls, hasLength(1));
    expect(find.byKey(const ValueKey('context-breakdown')), findsOneWidget);
    expect(find.byKey(const ValueKey('context-breakdown-system')), findsOneWidget);
  });

  testWidgets('a short window clamps the panel and scrolls instead of overflowing',
      (t) async {
    // 320dp tall is the case the two-thirds rule was written for.
    t.view.physicalSize = const Size(412, 320) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final calls = <String>[];
    await t.pumpWidget(host(_ring(
      load: () async => [
        for (final k in const [
          'system',
          'tools',
          'memoryInstructions',
          'summary',
          'messages',
          'meta_user_context',
          'tool_prompt',
        ])
          _row(k, 100),
      ],
      calls: calls,
    )));
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();
    expect(calls, hasLength(1));
    expect(find.byKey(const ValueKey('context-breakdown')), findsOneWidget);
    // The content is taller than the clamp; the viewport that holds it is not.
    final viewport = find.ancestor(
      of: find.byKey(const ValueKey('context-breakdown')),
      matching: find.byType(SingleChildScrollView),
    );
    // The popup itself scrolls too; the innermost ancestor is the clamp.
    expect(viewport, findsWidgets);
    final inner = viewport.first;
    final bound = ComposerContextUsage.breakdownPanelMaxFor(
      t.element(find.byKey(const ValueKey('context-breakdown'))),
    );
    expect(t.getRect(inner).height, lessThanOrEqualTo(bound + 0.5),
        reason: 'the panel never exceeds its clamp');
    expect(t.getRect(find.byKey(const ValueKey('context-breakdown'))).height,
        greaterThan(bound),
        reason: 'and the rows are taller than the clamp, so it scrolls');
    expect(t.takeException(), isNull, reason: 'and it scrolls, not overflows');
  });

  // The five sources the engine publishes, and the two the reference draws that
  // we have no counterpart for. The hub sends all seven; the popup must draw the
  // two it cannot measure as words rather than as a zero.
  const wireKeys = [
    'system',
    'tools',
    'memoryInstructions',
    'summary',
    'messages',
    'meta_user_context',
    'tool_prompt',
  ];
  const wireTokens = <String, int?>{
    'system': 1500,
    'tools': 7000,
    'memoryInstructions': 900,
    'summary': 0,
    'messages': 3300,
  };

  Widget ring({
    required ComposerLabels labels,
    required TaskUsage? usage,
    bool showEmpty = false,
  }) =>
      ComposerContextUsage(
        usage: usage,
        title: labels.contextTitle,
        description: labels.contextDescription,
        semanticLabel: labels.contextUsage,
        cacheHitRateTitle: labels.contextCacheHitRate,
        breakdownUnavailableLabel: labels.contextBreakdownUnavailable,
        breakdownFailedLabel: labels.contextBreakdownFailed,
        breakdownEstimateLabel: labels.contextBreakdownEstimate,
        providerCaption: labels.contextProviderCaption,
        estimateCaption: labels.contextEstimateCaption,
        noProviderCountLabel: labels.contextNoProviderCount,
        showEmpty: showEmpty,
        contextBreakdown: () async => [
          for (final k in wireKeys)
            ContextBreakdownRowView(
              key: k,
              label: labels.contextSourceLabel(k),
              tokens: wireTokens[k],
            ),
        ],
      );

  testWidgets('tapping the ring draws the popup: five measured sources, two named not counted',
      (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final en = await ReevL10n.delegate.load(const Locale('en'));
    final labels = composerLabelsFrom(en);
    await t.pumpWidget(host(ring(labels: labels, usage: _usage)));
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();

    // The popup itself, not a callback: every row is on screen with the
    // catalog's own name for its source.
    expect(find.byKey(const ValueKey('context-breakdown')), findsOneWidget);
    for (final k in wireKeys) {
      expect(find.text(labels.contextSourceLabel(k)), findsOneWidget,
          reason: 'the popup is missing the row for $k');
    }
    expect(find.text('System prompt'), findsOneWidget);
    expect(find.text('System tools'), findsOneWidget);
    expect(find.text('Memory and instructions'), findsOneWidget);
    expect(find.text('Summary'), findsOneWidget);
    expect(find.text('Messages'), findsOneWidget);
    expect(find.text('Meta context'), findsOneWidget);
    expect(find.text('Tool prompt'), findsOneWidget);

    final values = [
      for (final k in wireKeys)
        t.widget<Text>(find.byKey(ValueKey('context-breakdown-$k'))).data!,
    ];
    // A share is one isolated run (percentRun), so strip the marks before
    // asking what the row says.
    expect(values.where((v) => stripIsolates(v).endsWith('%')), hasLength(5),
        reason: 'five sources carry a share: $values');
    expect(values.where((v) => v == labels.contextBreakdownUnavailable),
        hasLength(2),
        reason: 'the two the wire cannot measure say so in words: $values');
    // The provider line says where its number came from, so the two numbers in
    // one popup do not read as one measurement.
    expect(find.text(labels.contextProviderCaption), findsOneWidget);
    expect(find.text(labels.contextBreakdownEstimate), findsOneWidget);
    expect(t.takeException(), isNull, reason: 'the popup does not overflow');
  });

  testWidgets('before the first response the popup says nothing was counted, and still lists the sources',
      (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final en = await ReevL10n.delegate.load(const Locale('en'));
    final labels = composerLabelsFrom(en);
    await t.pumpWidget(host(ring(labels: labels, usage: null, showEmpty: true)));
    await t.tap(find.byKey(const ValueKey('context-usage-empty')));
    await t.pumpAndSettle();

    expect(find.text(labels.contextNoProviderCount), findsOneWidget,
        reason: 'absent is said in words, not drawn as 0');
    expect(find.textContaining('0/'), findsNothing);
    expect(find.byKey(const ValueKey('context-breakdown')), findsOneWidget,
        reason: 'the breakdown is a local estimate and exists before any response');
    expect(find.text('Messages'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('the popup is Arabic in an Arabic composer', (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final labels = composerLabelsFrom(ar);
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: TextDirection.rtl,
        child: Material(child: Center(child: ring(labels: labels, usage: _usage))),
      ),
    ));
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();

    final arabic = RegExp(r'[\u0600-\u06FF]');
    for (final k in wireKeys) {
      final label = t
          .widgetList<Text>(find.byType(Text))
          .map((w) => w.data ?? '')
          .firstWhere((s) => s == labels.contextSourceLabel(k), orElse: () => '');
      expect(arabic.hasMatch(label), isTrue, reason: 'source $k read "$label"');
    }
    expect(
        find.text(labels.contextBreakdownUnavailable), findsNWidgets(2),
        reason: 'the unmeasured rows say so in Arabic');
    expect(find.textContaining('meta_user_context'), findsNothing);
    expect(t.takeException(), isNull);
  });

  // The header caption is a claim about where the number came from, so it has to
  // follow `contextWindow.source` rather than being printed over whatever arrived.
  // `provider` is the only label that earns the provider sentence; `estimate`,
  // an unrecognised label and no label at all all read as an estimate, because
  // the two mistakes are not equal: naming the provider for a local estimate is
  // a false claim, while calling a provider count an estimate is a weaker claim
  // about the same number.
  for (final (what, source, key) in [
    ('a provider count names the provider', 'provider',
        'context-provider-caption'),
    ('a compaction estimate says it is one', 'estimate',
        'context-estimate-caption'),
    ('an unrecognised label reads as an estimate', 'somewhere_else',
        'context-estimate-caption'),
    ('no label at all reads as an estimate', null, 'context-estimate-caption'),
  ]) {
    testWidgets('the provenance line follows the wire label: $what',
        (t) async {
      t.view.physicalSize = const Size(412, 915) * 2;
      t.view.devicePixelRatio = 2;
      addTearDown(t.view.reset);
      final en = await ReevL10n.delegate.load(const Locale('en'));
      final labels = composerLabelsFrom(en);
      final usage = TaskUsage(
          used: 42000, size: 200000, cacheHitRate: 0.9, source: source);
      await t.pumpWidget(host(ring(labels: labels, usage: usage)));
      await t.tap(find.byKey(const ValueKey('context-usage')));
      await t.pumpAndSettle();

      expect(find.byKey(ValueKey(key)), findsOneWidget,
          reason: 'source $source drew the wrong caption');
      final drawn = t.widget<Text>(find.byKey(ValueKey(key))).data!;
      expect(drawn,
          key == 'context-provider-caption'
              ? labels.contextProviderCaption
              : labels.contextEstimateCaption);
      // The other sentence is not on screen: two provenance claims in one popup
      // would leave the reader to pick one.
      expect(
          find.text(key == 'context-provider-caption'
              ? labels.contextEstimateCaption
              : labels.contextProviderCaption),
          findsNothing);
      expect(t.takeException(), isNull);
    });
  }

  testWidgets('an estimate after a compaction says so in Arabic', (t) async {
    t.view.physicalSize = const Size(412, 915) * 2;
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final ar = await ReevL10n.delegate.load(const Locale('ar'));
    final labels = composerLabelsFrom(ar);
    final usage = TaskUsage(
        used: 42000, size: 200000, cacheHitRate: 0.9, source: 'estimate');
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: TextDirection.rtl,
        child: Material(child: Center(child: ring(labels: labels, usage: usage))),
      ),
    ));
    await t.tap(find.byKey(const ValueKey('context-usage')));
    await t.pumpAndSettle();
    final caption =
        t.widget<Text>(find.byKey(const ValueKey('context-estimate-caption')));
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(caption.data!), isTrue,
        reason: 'estimate caption read "${caption.data}"');
    expect(caption.data, isNot(labels.contextProviderCaption));
    expect(t.takeException(), isNull);
  });
}
