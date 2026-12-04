import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';

Widget app(Widget child) => MaterialApp(
      theme: ReevTheme.zaiLight(),
      debugShowCheckedModeBanner: false,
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
/// order (ConversationStatusPanel.tsx:1786-1830): the step being worked on,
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
}
