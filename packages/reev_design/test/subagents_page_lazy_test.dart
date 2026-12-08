import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

String _body(String n) => 'Stop $n?';
String _pct(int v) => '$v%';
String _num(int v) => '$v';

const _labels = ReevSubagentsLabels(
  activeTitle: 'Active',
  settingsTitle: 'Settings',
  thresholdTitle: 'Threshold',
  thresholdHint: 'hint',
  actionTitle: 'Action',
  compactTitle: 'Compact',
  compactBody: 'body',
  handoffTitle: 'Handoff',
  handoffBody: 'body',
  offTitle: 'Off',
  offBody: 'body',
  maxDepthTitle: 'Depth',
  maxDepthHint: 'hint',
  decreaseLabel: 'less',
  increaseLabel: 'more',
  stopLabel: 'Stop',
  handoffLabel: 'Handoff',
  stopConfirmTitle: 'Stop?',
  stopConfirmBody: _body,
  stopConfirmAction: 'Stop',
  stopConfirmCancel: 'Cancel',
  contextLabel: 'Context used',
  tokensCaption: 'tokens',
  overThreshold: 'over',
  stateRunning: 'Running',
  stateStopping: 'Stopping',
  stateStopped: 'Stopped',
  stateHandedOff: 'Handed off',
  stateDone: 'Done',
  stateFailed: 'Failed',
  emptyTitle: 'No active subagents',
  errorTitle: 'Error',
  retryLabel: 'Retry',
  offlineLabel: 'Offline',
  formatPercent: _pct,
  formatNumber: _num,
);

List<ReevSubagentRun> runs(int n) => [
      for (var i = 0; i < n; i++)
        ReevSubagentRun(
          id: 'r$i',
          name: 'run $i',
          state: i.isEven ? ReevRunState.running : ReevRunState.done,
          contextPct: 10 + (i % 60),
          tokensLabel: '1k / 200k',
          sessionId: 's$i',
        ),
    ];

Widget host(int n, {ReevViewState state = ReevViewState.content}) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: ReevSubagentsPage(
          state: state,
          labels: _labels,
          policy: const ReevSubagentPolicy(),
          runs: runs(n),
        ),
      ),
    );

/// Run cards in the tree. A card that is not mounted was never built, so this
/// is the number of cards the page actually built.
int cards(WidgetTester t) =>
    t.allWidgets.whereType<ReevSubagentRunCard>().length;

void main() {
  testWidgets('300 runs build only the cards on screen', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(host(300));
    await t.pumpAndSettle();
    // ignore: avoid_print
    print('SUBAGENTPAGE runs=300 cards=${cards(t)}');
    expect(cards(t), lessThan(20),
        reason: 'a long run list must not build every card');
    expect(t.takeException(), isNull);
  });

  testWidgets('five runs all render', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(host(5));
    await t.pumpAndSettle();
    // ignore: avoid_print
    print('SUBAGENTPAGE runs=5 cards=${cards(t)}');
    expect(cards(t), 5);
    expect(find.text('run 0'), findsOneWidget);
    expect(find.text('run 4'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('the empty state still renders', (t) async {
    t.view.physicalSize = const Size(390, 800);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(host(0, state: ReevViewState.empty));
    await t.pump();
    expect(cards(t), 0);
    expect(find.text('No active subagents'), findsOneWidget);
  });
}
