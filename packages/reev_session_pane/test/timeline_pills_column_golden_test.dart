import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/roster_model.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/agent_pill.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/more_row.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/roster_parts.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/station_meta.dart';

TimelinePill pill(String key, {StepRunStatus? status}) => TimelinePill(
      key: key,
      lane: LaneRef(id: 'agent:$key', laneClass: LaneClass.agent),
      laneClass: LaneClass.agent,
      status: status,
      stepIds: const [],
      runtimeName: 'agent $key',
    );

/// The pill layer in one column: pills in every status, the open affordance,
/// the card and door forms of the more row, tally + meter, station meta and
/// the holes chip. One static frame per theme/locale for eye-checking.
Widget pillColumn(BuildContext context) {
  const counts = <StepRunStatus, int>{
    StepRunStatus.done: 4,
    StepRunStatus.running: 1,
    StepRunStatus.failed: 2,
    StepRunStatus.pending: 3,
  };
  final more = RosterMore(
    count: 7,
    deck: [pill('e'), pill('f'), pill('g')],
    failed: 2,
  );
  final station = TimelineStation(
    id: 's',
    naming: PhaseNaming(id: 's'),
    pills: const [],
    status: StepRunStatus.running,
    visited: true,
    rounds: 2,
    onLoop: true,
    track: 0,
    fraction: (settled: 3, observed: 5),
  );
  return SizedBox(
    width: 360,
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          WorkflowAgentPill(
            name: 'planner',
            laneClass: LaneClass.agent,
            status: StepRunStatus.done,
            avatarIndex: 1,
          ),
          const SizedBox(height: 6),
          WorkflowAgentPill(
            name: 'researcher',
            laneClass: LaneClass.agent,
            status: StepRunStatus.running,
            avatarIndex: 2,
          ),
          const SizedBox(height: 6),
          WorkflowAgentPill(
            name: 'critic',
            laneClass: LaneClass.agent,
            status: StepRunStatus.failed,
            avatarIndex: 3,
          ),
          const SizedBox(height: 6),
          WorkflowAgentPill(
            name: 'scribe with a fairly long runtime name',
            laneClass: LaneClass.agent,
            status: null,
            avatarIndex: 4,
          ),
          const SizedBox(height: 6),
          WorkflowAgentPill(
            name: 'doorman',
            laneClass: LaneClass.agent,
            status: StepRunStatus.done,
            avatarIndex: 5,
            open: WorkflowAgentPillOpen(onOpen: () {}, label: 'open agent'),
          ),
          const SizedBox(height: 12),
          WorkflowMoreRow(more: more, onOpen: () {}),
          const SizedBox(height: 6),
          WorkflowMoreRow(
            more: more,
            onOpen: () {},
            door: (open: false, tally: counts),
          ),
          const SizedBox(height: 12),
          const RosterTally(counts: counts),
          const SizedBox(height: 8),
          const RosterMeter(counts: counts),
          const SizedBox(height: 8),
          const RosterMeter(counts: counts, mini: true),
          const SizedBox(height: 12),
          StationMeta(station: station),
          const SizedBox(height: 8),
          Row(children: [
            const HoleFillMark(holeId: 'hole#ab12cd34'),
            const SizedBox(width: 8),
            HoleWaitingMeta(
                hole: TimelineHole(
                    siteId: 'hole#ef56gh78',
                    state: TimelineHoleState.waiting)),
            const SizedBox(width: 8),
            HolesWaitingChip(count: 3, onOpen: () {}),
          ]),
        ],
      ),
    ),
  );
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(WidgetTester t, Size sz, Brightness b, Locale locale,
      String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: locale,
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: GlobalMaterialLocalizations.delegates,
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: Scaffold(
          body: Align(
            alignment: Alignment.topCenter,
            child: Builder(builder: pillColumn),
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 400));
    await expectLater(
        find.byKey(const Key('shot')),
        matchesGoldenFile(
            'goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    testWidgets('pill column en dark $tag', (t) =>
        shot(t, sz, Brightness.dark, const Locale('en'), 'timeline_pills_en_dark'));
    testWidgets('pill column en light $tag', (t) =>
        shot(t, sz, Brightness.light, const Locale('en'), 'timeline_pills_en_light'));
    testWidgets('pill column ar dark $tag', (t) =>
        shot(t, sz, Brightness.dark, const Locale('ar'), 'timeline_pills_ar_dark'));
  }
}
