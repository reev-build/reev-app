import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

const _labels = (
  success: 'Succeeded',
  failed: 'Failed',
  running: 'Running',
  skipped: 'Skipped',
);

List<ReevAutomation> _automations(int n) => [
  for (var i = 0; i < n; i++)
    ReevAutomation(
      id: 'a$i',
      name: 'automation $i',
      subtitle: 'daily at 9:00 · next run tomorrow',
      enabled: i.isEven,
      lastStatus: i.isEven ? ReevRunStatus.success : ReevRunStatus.failed,
    ),
];

List<ReevAutomationRun> _runs(int n) => [
  for (var i = 0; i < n; i++)
    ReevAutomationRun(
      status: i.isEven ? ReevRunStatus.success : ReevRunStatus.skipped,
      timeLabel: 'today 0${i % 10}:00',
      durationLabel: '3.2s',
      summary: i.isEven ? 'run $i summary' : '',
    ),
];

Widget _app(TextDirection dir, Widget body) => MaterialApp(
  theme: ReevTheme.zaiDark(),
  debugShowCheckedModeBanner: false,
  builder: (c, child) => Directionality(textDirection: dir, child: child!),
  home: Scaffold(
    backgroundColor: const Color(0xFF111111),
    body: Align(
      alignment: Alignment.topLeft,
      child: RepaintBoundary(
        key: const Key('shot'),
        child: SizedBox(width: 390, height: 700, child: body),
      ),
    ),
  ),
);

Widget _view(int automations, int runs, {bool offline = true}) =>
    ReevAutomationsView(
      state: ReevViewState.content,
      emptyTitle: 'empty',
      errorTitle: 'error',
      retryLabel: 'retry',
      historyLabel: 'Run history',
      offlineLabel: 'You are offline',
      editLabel: 'Edit',
      runLabels: _labels,
      offline: offline,
      automations: _automations(automations),
      runs: _runs(runs),
    );

/// The pre-lazy composition: an eager ListView whose children are the two
/// Column bodies. Kept here as the parity baseline.
Widget _eager(int automations, int runs, {bool offline = true}) => ListView(
  padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
  children: [
    if (offline) ...[
      const ReevOfflineBanner(label: 'You are offline'),
      const SizedBox(height: ReevSpacing.s4),
    ],
    ReevAutomationList(
      automations: _automations(automations),
      editLabel: 'Edit',
      runLabels: _labels,
    ),
    if (runs > 0) ...[
      const SizedBox(height: ReevSpacing.s6),
      Builder(
        builder: (context) => Text(
          'Run history',
          style: context.typography.caption.copyWith(
            color: reevLegibleText(
              context.colors.foregroundSubtle,
              context.colors.background,
              context.colors.foreground,
            ),
          ),
        ),
      ),
      const SizedBox(height: ReevSpacing.s2),
      ReevAutomationRunHistory(runs: _runs(runs), runLabels: _labels),
    ],
  ],
);

void main() {
  testWidgets('lazy: automations page builds only the visible rows', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(_app(TextDirection.ltr, _view(2000, 2000)));
    final switches = find.byType(ReevSwitch).evaluate().length;
    final badges = find.byType(ReevBadge).evaluate().length;
    // ignore: avoid_print
    print(
      'AUTOMATIONS_COUNT switches: $switches, badges: $badges of 2000+2000 rows',
    );
    expect(switches, greaterThan(0));
    expect(switches, lessThan(30));
    expect(badges, lessThan(30));
    // Far-away content is not built at all.
    expect(find.text('automation 1999'), findsNothing);
    expect(find.text('today 09:00'), findsNothing);
  });

  testWidgets('scrollable variants build only the visible rows', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      _app(
        TextDirection.ltr,
        ReevAutomationRunHistory(
          runs: _runs(2000),
          runLabels: _labels,
          scrollable: true,
        ),
      ),
    );
    final badges = find.byType(ReevBadge).evaluate().length;
    // ignore: avoid_print
    print('RUNHISTORY_COUNT badges: $badges of 2000');
    expect(badges, greaterThan(0));
    expect(badges, lessThan(30));
  });

  for (final dir in TextDirection.values) {
    testWidgets('lazy view is pixel-identical to the eager composition (${dir.name})', (t) async {
      t.view.physicalSize = const Size(390, 800);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      Future<List<int>> shot(Widget w) async {
        await t.pumpWidget(_app(dir, w));
        await t.pump(const Duration(milliseconds: 100));
        final boundary = t.renderObject<RenderRepaintBoundary>(find.byKey(const Key('shot')));
        return (await t.runAsync(() async {
          final img = await boundary.toImage();
          final data = await img.toByteData(format: ui.ImageByteFormat.rawRgba);
          return data!.buffer.asUint8List().toList();
        }))!;
      }

      final eager = await shot(_eager(4, 3));
      final lazy = await shot(_view(4, 3));
      expect(lazy, eager);
    });
  }
}
