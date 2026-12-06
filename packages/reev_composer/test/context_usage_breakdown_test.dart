// The ring's popup gets its breakdown through one optional loader. Three
// things can fail silently here, and all three have been seen in this codebase:
// the panel renders but the loader is never called (a panel of nothing), the
// clamp is missing so seven rows overflow a short window, and the popup reports
// a height that disagrees with what it draws.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, Material;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' show TaskUsage;

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Material(child: Center(child: child)),
    );

const _usage = TaskUsage(used: 42000, size: 200000, cacheHitRate: 0.9);

List<ContextBreakdownRowView> _rows() => [
      ContextBreakdownRowView.humanized('system', tokens: 1200),
      ContextBreakdownRowView.humanized('messages', tokens: 30000),
    ];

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
          ContextBreakdownRowView.humanized(k, tokens: 100),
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
}
