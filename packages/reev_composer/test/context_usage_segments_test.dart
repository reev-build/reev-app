// Row 131: the popup's usage bar is divided by source, from the same rows the
// panel lists. The failure this guards against is the one that looks fine on
// screen: a bar whose segments are plausible but whose shares are not the rows'
// shares, so the widest colour is not the biggest source. Every assertion here
// compares the drawn width against the number the row prints, computed from the
// rows' own total.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, Material;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart' show TaskUsage;

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Material(child: Center(child: child)),
    );

const _usage = TaskUsage(used: 42000, size: 200000, cacheHitRate: 0.9);

final l = lookupReevL10n(const Locale('en'));

// Labelled the way the app labels them, through the call site's function.
ContextBreakdownRowView _row(String key, int? tokens) => ContextBreakdownRowView(
      key: key,
      label: contextSourceLabelFrom(l, key),
      tokens: tokens,
    );

Widget _ring(ContextBreakdownLoad load) => ComposerContextUsage(
      usage: _usage,
      title: 'Context',
      description: 'How full the window is',
      semanticLabel: (used, total) => 'Context usage $used of $total',
      contextBreakdown: load,
    );

Future<void> _open(WidgetTester t, ContextBreakdownLoad load) async {
  t.view.physicalSize = const Size(412, 915) * 2;
  t.view.devicePixelRatio = 2;
  addTearDown(t.view.reset);
  await t.pumpWidget(host(_ring(load)));
  await t.tap(find.byKey(const ValueKey('context-usage')));
  await t.pumpAndSettle();
}

void main() {
  group('the segments', () {
    test('are the measured rows, sharing the rows\' own total', () {
      final rows = [
        _row('system', 1200),
        _row('messages', 30000),
        // A source the hub did not count is a row, not a segment: a width for
        // it would be a zero nobody measured.
        _row('summary', null),
      ];
      final segs = contextUsageSegments(rows);

      expect(segs.map((s) => s.key), ['system', 'messages']);
      expect(contextBreakdownTotal(rows), 31200);
      expect(segs.first.share, closeTo(1200 / 31200, 1e-9));
      expect(segs.last.share, closeTo(30000 / 31200, 1e-9));
      expect(segs.fold<double>(0, (sum, s) => sum + s.share), closeTo(1.0, 1e-9),
          reason: 'the shares are a division of one total, so they sum to it');
    });

    test('are none when nothing was measured', () {
      expect(contextUsageSegments(const []), isEmpty);
      expect(contextUsageSegments([_row('summary', null)]), isEmpty);
      expect(contextUsageSegments([_row('summary', 0)]), isEmpty);
    });
  });

  testWidgets('the drawn widths are the shares the rows print', (t) async {
    final rows = [
      _row('system', 1200),
      _row('messages', 30000),
      _row('summary', null),
    ];
    await _open(t, () async => rows);

    final bar = t.getSize(find.byType(ContextBreakdownBar));
    final used = bar.width * (42000 / 200000);
    final total = contextBreakdownTotal(rows);

    for (final (key, tokens) in [('system', 1200), ('messages', 30000)]) {
      final w = t.getSize(find.byKey(ValueKey('context-segment-$key'))).width;
      expect(w, closeTo(used * tokens / total, 1.0),
          reason: '$key is drawn at its share of the used width');
      // And the row beside it prints the same share.
      final printed =
          t.widget<Text>(find.byKey(ValueKey('context-breakdown-$key'))).data;
      expect(printed, breakdownShareLabel(tokens, total),
          reason: 'the bar and the row are two drawings of one number');
    }

    // The segments fill the used part of the track and no more: the remainder
    // is the unfilled window, not a segment nobody claimed.
    final filled = t
            .getSize(find.byKey(const ValueKey('context-segment-system')))
            .width +
        t.getSize(find.byKey(const ValueKey('context-segment-messages'))).width;
    expect(filled, closeTo(used, 1.0));

    // A source the hub did not count draws no stretch of the bar.
    expect(find.byKey(const ValueKey('context-segment-summary')), findsNothing);
    expect(find.byKey(const ValueKey('context-breakdown-summary')),
        findsOneWidget,
        reason: 'but its row is still listed, saying it was not counted');
  });

  testWidgets('with no measured breakdown it is the plain fraction bar',
      (t) async {
    await _open(t, () async => [_row('summary', null)]);

    expect(find.byType(ContextBreakdownBar), findsOneWidget);
    expect(find.byKey(const ValueKey('context-bar-filled')), findsOneWidget);
    expect(find.byKey(const ValueKey('context-segment-summary')), findsNothing);
  });

  testWidgets('a failed read leaves the plain bar and no segments', (t) async {
    await _open(t, () async => null);

    expect(find.byKey(const ValueKey('context-bar-filled')), findsOneWidget);
    expect(find.byKey(const ValueKey('context-breakdown-failed')), findsOneWidget);
  });
}
