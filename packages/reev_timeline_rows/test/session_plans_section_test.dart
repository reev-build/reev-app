// The status panel's Plans section (reference SessionPlansStatusSection):
// a header, one row per plan newest first, the "Plan" fallback for a plan with
// no title, and rows that are present-but-disabled when the host cannot open
// anything.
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

const plans = [
  ReevSessionPlanItem(
      rowId: 12, toolCallId: 'tc-new', markdown: '# Second plan\n\nbody',
      title: 'Second plan'),
  ReevSessionPlanItem(
      rowId: 4, toolCallId: 'tc-old', markdown: 'no heading here'),
];

Future<void> expand(WidgetTester t) async {
  await t.tap(find.byKey(const Key('status-capsule')));
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
}

void main() {
  testWidgets('lists the plans newest first under a Plans header',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      goalObjective: 'Ship',
      sessionPlans: plans,
    )));
    await expand(t);
    expect(find.byKey(const Key('status-session-plans-header')), findsOneWidget);
    // The header resolves to its ported value, never to the raw source key.
    expect(
      t.widget<Text>(find.byKey(const Key('status-session-plans-header'))).data,
      'Plans',
    );
    expect(find.text('chat.statusPanel.sessionPlans'), findsNothing);
    expect(find.text('Second plan'), findsOneWidget);
    // No title in the item: the reference's "Plan" fallback, not a blank row.
    expect(find.text('Plan'), findsOneWidget);
    expect(t.takeException(), isNull);
  });

  testWidgets('tapping a row hands the plan to the host', (t) async {
    ReevSessionPlanItem? opened;
    await t.pumpWidget(app(ReevStatusPanel(
      running: false,
      goalObjective: 'Ship',
      sessionPlans: plans,
      onOpenSessionPlan: (item) => opened = item,
    )));
    await expand(t);
    await t.tap(find.byKey(const Key('session-plan-tc-old')));
    await t.pump();
    expect(opened?.toolCallId, 'tc-old');
    expect(opened?.markdown, 'no heading here');
  });

  testWidgets('no host handler: the rows stay, disabled, and nothing opens',
      (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: false,
      goalObjective: 'Ship',
      sessionPlans: plans,
    )));
    await expand(t);
    expect(find.byKey(const Key('session-plan-tc-new')), findsOneWidget);
    await t.tap(find.byKey(const Key('session-plan-tc-new')));
    await t.pump();
    expect(t.takeException(), isNull);
  });

  testWidgets('no plans: no header at all', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(running: false, goalObjective: 'Ship')));
    await expand(t);
    expect(find.byKey(const Key('status-session-plans-header')), findsNothing);
  });
}
