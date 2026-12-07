import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

Widget app(Widget child) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      home: Scaffold(
        body: Align(
          alignment: Alignment.topCenter,
          child: SizedBox(width: 390, child: child),
        ),
      ),
    );

String capsuleText(WidgetTester t) =>
    t.widget<Text>(find.byKey(const Key('status-capsule-text'))).data!;

/// d206b: the collapsed capsule picks its one line by the reference's priority
/// order (ConversationStatusPanel.tsx:1786-1830 @82a618d4): the step being worked on,
/// then the goal, then file changes, then the last finished step, then the
/// plain done/total count, then running background work.
void main() {
  testWidgets('the running step is what the capsule says', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      goalObjective: 'Ship',
      additions: 10,
      deletions: 2,
      plan: [
        ReevPlanItem('1', 'Read the reference', ReevPlanStatus.completed),
        ReevPlanItem('2', 'Cut the patch', ReevPlanStatus.inProgress),
        ReevPlanItem('3', 'Render it', ReevPlanStatus.pending),
      ],
    )));
    expect(capsuleText(t), 'Cut the patch');
  });

  testWidgets('nothing running: the first pending step, not the goal',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      goalObjective: 'Ship',
      plan: [
        ReevPlanItem('1', 'Read the reference', ReevPlanStatus.completed),
        ReevPlanItem('2', 'Cut the patch', ReevPlanStatus.pending),
      ],
    )));
    expect(capsuleText(t), 'Cut the patch');
  });

  testWidgets('no plan: the goal title', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
        running: true, goalObjective: 'Green the settings lane')));
    expect(capsuleText(t), 'Green the settings lane');
  });

  testWidgets('every step done: the last finished step', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: false, plan: [
      ReevPlanItem('1', 'Read the reference', ReevPlanStatus.completed),
      ReevPlanItem('2', 'Cut the patch', ReevPlanStatus.completed),
    ])));
    expect(capsuleText(t), 'Cut the patch');
  });

  testWidgets('no goal, no changes, no plan: the running work count',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true, works: [
      ReevBackgroundWorkItem(workId: 'w1', title: 'pnpm test', kind: 'bash'),
    ])));
    expect(find.byKey(const Key('status-capsule')), findsOneWidget);
    expect(find.textContaining('1'), findsWidgets);
  });

  testWidgets('nothing to summarise: the panel renders nothing at all',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: true)));
    expect(find.byKey(const Key('status-capsule')), findsNothing);
  });

  testWidgets('tap expands, the close control collapses', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      plan: [ReevPlanItem('1', 'Cut the patch', ReevPlanStatus.inProgress)],
    )));
    expect(find.text('Cut the patch'), findsOneWidget);
    expect(find.byKey(const Key('status-collapse')), findsNothing);
    await t.tap(find.byKey(const Key('status-capsule')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    // Expanded: the header, the plan section and the collapse control.
    expect(find.byKey(const Key('status-collapse')), findsOneWidget);
    expect(find.text('Working'), findsOneWidget);
    expect(find.byKey(const Key('status-capsule-text')), findsNothing);
    await t.tap(find.byKey(const Key('status-collapse')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byKey(const Key('status-capsule-text')), findsOneWidget);
    expect(find.text('Working'), findsNothing);
  });

  // d238: the priority chain now follows the full list the reference used at
  // v3.18.2 (fec9759, ConversationStatusPanel.tsx:1826-1900, `summaryMetric`;
  // the chain is gone at 82a618d4), not just the four it had.

  testWidgets('a live workflow outranks the plan step being worked on',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      plan: [ReevPlanItem('1', 'Cut the patch', ReevPlanStatus.inProgress)],
      works: [
        ReevBackgroundWorkItem(
            workId: 'run-1', title: 'Nightly sweep', kind: 'workflow', settled: 2, total: 5),
      ],
    )));
    expect(capsuleText(t), 'Nightly sweep');
    expect(find.text('\u20662/5\u2069'), findsOneWidget);
  });

  testWidgets('an open goal shows when no step is running', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      goalObjective: 'Green the lane',
      goalStatus: 'paused',
    )));
    expect(capsuleText(t), 'Green the lane');
  });

  testWidgets('a verified goal loses to git changes but beats a finished step',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      goalObjective: 'Green the lane',
      goalStatus: 'verified',
      additions: 3,
      deletions: 1,
      plan: [ReevPlanItem('1', 'Read it', ReevPlanStatus.completed)],
    )));
    expect(capsuleText(t), 'Changes');
    expect(find.text('\u2066+3\u2069'), findsOneWidget);
    expect(find.text('\u2066-1\u2069'), findsOneWidget);
  });

  testWidgets('a verified goal with no changes says the goal', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      goalObjective: 'Green the lane',
      goalStatus: 'verified',
      plan: [ReevPlanItem('1', 'Read it', ReevPlanStatus.completed)],
    )));
    expect(capsuleText(t), 'Green the lane');
  });

  testWidgets('the latest saved plan is named when no step is live',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      sessionPlanTitle: 'Settings migration plan',
    )));
    expect(capsuleText(t), 'Settings migration plan');
  });

  testWidgets('a running count falls back below the saved plan', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      sessionPlanTitle: 'Settings migration plan',
      runningSubagent: 2,
    )));
    // The saved plan outranks a live count, per the reference's own note that
    // counts must not compete with a primary state.
    expect(capsuleText(t), 'Settings migration plan');
  });

  testWidgets('with nothing else, the live count speaks', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      runningSubagent: 2,
    )));
    expect(capsuleText(t), '2 running');
  });

  testWidgets('with only finished work left, ended workflows keep the capsule',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      endedWorkflows: 3,
    )));
    expect(capsuleText(t), 'Ended workflows');
    expect(find.text('\u20663\u2069'), findsOneWidget);
  });

  testWidgets('file changes say Changes, never the raw key', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      additions: 2,
      deletions: 0,
    )));
    expect(capsuleText(t), 'Changes');
    expect(capsuleText(t).startsWith('chat.'), isFalse);
  });

  testWidgets('the display-mode menu opens with the one mode selected',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      plan: [ReevPlanItem('1', 'Cut the patch', ReevPlanStatus.inProgress)],
    )));
    await t.tap(find.byKey(const Key('status-capsule')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    await t.tap(find.byKey(const Key('status-display-menu')));
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    expect(find.byKey(const Key('status-display-mode-auto')), findsOneWidget);
    expect(find.text('Auto expand'), findsOneWidget);
    // The label is the control's tooltip, not a line in the menu.
    final menu = t.widget<PopupMenuButton<ReevStatusDisplayMode>>(
        find.byKey(const Key('status-display-menu')));
    expect(menu.tooltip, 'Status panel display mode');
  });
}
