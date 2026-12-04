import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

ReevSubagentRun run({String sessionId = ''}) => ReevSubagentRun(
      id: 'run-1',
      name: 'Explore the auth flow',
      state: ReevRunState.running,
      contextPct: 12,
      tokensLabel: '12.4k',
      sessionId: sessionId,
    );

ReevSubagentsLabels labels() => ReevSubagentsLabels(
      activeTitle: 'Active subagents',
      settingsTitle: 'Context management',
      thresholdTitle: 'Context threshold',
      thresholdHint: 'hint',
      actionTitle: 'At the threshold',
      compactTitle: 'Compact early',
      compactBody: 'body',
      handoffTitle: 'Close and hand off',
      handoffBody: 'body',
      offTitle: 'Off',
      offBody: 'body',
      maxDepthTitle: 'Max nesting depth',
      maxDepthHint: 'hint',
      decreaseLabel: 'Decrease',
      increaseLabel: 'Increase',
      stopLabel: 'Stop',
      handoffLabel: 'Hand off',
      stopConfirmTitle: 'Stop this subagent?',
      stopConfirmBody: (n) => '$n stops now.',
      stopConfirmAction: 'Stop',
      stopConfirmCancel: 'Cancel',
      contextLabel: 'Context used',
      tokensCaption: 'Tokens',
      overThreshold: 'Over threshold',
      stateRunning: 'Running',
      stateStopping: 'Stopping',
      stateStopped: 'Stopped',
      stateHandedOff: 'Handed off',
      stateDone: 'Done',
      stateFailed: 'Failed',
      emptyTitle: 'No active subagents',
      errorTitle: 'Could not load subagents',
      retryLabel: 'Retry',
      offlineLabel: 'Offline',
      formatPercent: (p) => '$p%',
      formatNumber: (n) => '$n',
    );

/// d211: a row opens its child chat when the run carries a childSessionId, and
/// shows no affordance at all when it does not (a dead tap target is worse
/// than none).
void main() {
  testWidgets('a run with a child session opens it on tap', (t) async {
    String? opened;
    await t.pumpWidget(app(ReevSubagentsPage(
      state: ReevViewState.content,
      labels: labels(),
      policy: const ReevSubagentPolicy(),
      runs: [run(sessionId: 'child-1')],
      onOpen: (id) => opened = id,
    )));
    await t.pump();
    expect(find.byKey(const Key('subagent-run-open')), findsOneWidget);
    await t.tap(find.byKey(const Key('subagent-run-open')));
    await t.pump();
    expect(opened, 'child-1');
  });

  testWidgets('a run without a child session is not tappable', (t) async {
    await t.pumpWidget(app(ReevSubagentsPage(
      state: ReevViewState.content,
      labels: labels(),
      policy: const ReevSubagentPolicy(),
      runs: [run()],
      onOpen: (_) {},
    )));
    await t.pump();
    expect(find.byKey(const Key('subagent-run-open')), findsNothing);
  });
}
