import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'host.dart';

Widget app(Widget child) => hostApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      builder: (context, c) => Directionality(
        textDirection: TextDirection.ltr,
        child: c!,
      ),
      home: Scaffold(
        body: Align(
          alignment: Alignment.topCenter,
          child: SizedBox(width: 390, child: child),
        ),
      ),
    );

/// The panel starts collapsed as a capsule and its agents section starts
/// collapsed too, so both taps are part of reaching the row.
Future<void> openAgents(WidgetTester t) async {
  await t.tap(find.byKey(const Key('status-capsule')));
  await t.pump();
  await t.pump(const Duration(milliseconds: 400));
  await t.tap(find.byKey(const Key('status-panel-agents-header')));
  await t.pump();
  await t.pump(const Duration(milliseconds: 300));
}

/// One work beside the agents so the panel has live content to show: the
/// capsule draws nothing when a session has nothing running but children.
const _oneWork = ReevBackgroundWorkItem(workId: 'w1', title: 'A work');

/// The agent row's label. The reference draws the child's own title and nothing
/// else (ConversationStatusPanel.tsx, the running-subagent row), so an unnamed
/// child shows no name at all - it must not fall back to the child session id,
/// which is an engine id and not a name a reader can use.
void main() {
  testWidgets('a named child draws its own title', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      works: [_oneWork],
      runningAgents: [
        ReevRunningAgentItem('child-1', 'Review the migration plan'),
      ],
    )));
    await openAgents(t);
    expect(find.text('Review the migration plan'), findsOneWidget);
  });

  testWidgets('an unnamed child draws no id in place of a name', (t) async {
    await t.pumpWidget(app(const ReevStatusPanel(
      running: true,
      works: [_oneWork],
      runningAgents: [
        ReevRunningAgentItem('child-2', ''),
      ],
    )));
    await openAgents(t);
    // The row is still there with its affordances; only the name is absent.
    expect(find.byKey(const Key('status-panel-agent-child-2')), findsOneWidget);
    expect(find.text('child-2'), findsNothing);
  });
}
