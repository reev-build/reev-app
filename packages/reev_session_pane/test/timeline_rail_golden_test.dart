import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/stage_lamps.dart';
import 'package:reev_session_pane/src/logic/status_dots.dart';
import 'package:reev_session_pane/src/logic/stream_chevrons.dart';
import 'package:reev_session_pane/src/logic/timeline_arcs.dart';
import 'package:reev_session_pane/src/logic/timeline_geometry.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/timeline_tracks.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/march_light.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/rail_painters.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/status_lamp.dart';

TimelineStation st(String id, {int track = 0, StepRunStatus? status}) =>
    TimelineStation(
      id: id,
      naming: PhaseNaming(id: id),
      pills: const [],
      status: status,
      visited: status != null,
      rounds: 0,
      onLoop: false,
      track: track,
    );

/// A banded model with a fork/merge, a marching rail, a plain arc and a
/// marching stream arc, plus lamps in every status: the whole rail layer in
/// one static frame for eye-checking geometry and colours.
Widget railCanvas(BuildContext context) {
  final stations = [
    st('a', status: StepRunStatus.done),
    st('b', status: StepRunStatus.done),
    st('c', status: StepRunStatus.running),
    st('d', track: 1, status: StepRunStatus.failed),
    st('e'),
  ];
  final band = TimelineBand(from: 1, to: 3, pred: 0, join: 4, tracks: [
    const TimelineTrack(
        stations: [1, 2], entry: TimelineInk.faint, exit: TimelineInk.march),
    const TimelineTrack(
        stations: [3], entry: TimelineInk.strong, exit: TimelineInk.faint),
  ]);
  final model = WorkflowTimelineModel(
    stations: stations,
    rails: [
      TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
      TimelineRail(from: 1, to: 2, ink: TimelineInk.march),
      TimelineRail(from: 1, to: 3, ink: TimelineInk.strong, kind: TimelineRailKind.fork),
      TimelineRail(from: 3, to: 4, ink: TimelineInk.faint, kind: TimelineRailKind.merge),
      TimelineRail(from: 2, to: 4, ink: TimelineInk.march),
    ],
    arcs: [
      TimelineArc(from: 0, to: 2, lane: 0, air: 0, ink: TimelineInk.faint),
      TimelineArc(from: 2, to: 4, lane: 1, air: 0, ink: TimelineInk.march, stream: true),
    ],
    bands: [band],
    runningIndex: 2,
    live: true,
    fills: const [],
  );
  const layout =
      TimelineLayout(rowY: [86, 62], capY: 98, pillsTop: 116, inset: 24, banded: true);
  final tracks = timelineRailPieces(model, layout);
  final arcs = timelineArcPieces(model.arcs, model.bands, stations, layout);
  final c = context.colors;
  final d = context.domainColors;
  return SizedBox(
    width: 880,
    height: 150,
    child: Stack(
      children: [
        CustomPaint(
          size: const Size(880, 150),
          painter: TracksPainter(
              tracks, d.workflowTrace, d.workflowTraceStrong, c.warning),
        ),
        CustomPaint(
          size: const Size(880, 150),
          painter: ArcsPainter(
              arcs, d.workflowTrace, d.workflowTraceStrong, c.warning),
        ),
        for (var i = 0; i < stations.length; i++)
          Positioned(
            left: lampX(i, layout.inset) - 5,
            top: layout.rowY[stations[i].track] - 5,
            child: StatusLamp(
              spec: statusDot(stations[i].status ?? StepRunStatus.pending),
            ),
          ),
        for (final a in arcs)
          if (a.chevrons != null)
            Positioned(
              left: a.chevrons!.x -
                  streamChevronBox(a.chevronDirection!).width / 2,
              top: a.chevrons!.y -
                  streamChevronBox(a.chevronDirection!).height / 2,
              child: StreamChevrons(
                x: a.chevrons!.x,
                y: a.chevrons!.y,
                direction: a.chevronDirection!,
                ink: a.ink,
              ),
            ),
      ],
    ),
  );
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(
      WidgetTester t, Size sz, Brightness b, double dx, String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: Scaffold(
          body: Center(
            child: ClipRect(
              child: OverflowBox(
                maxWidth: 880,
                child: Transform.translate(
                  offset: Offset(dx, 0),
                  child: Builder(builder: railCanvas),
                ),
              ),
            ),
          ),
        ),
      ),
    ));
    await t.pump(const Duration(milliseconds: 200));
    await expectLater(find.byKey(const Key('shot')),
        matchesGoldenFile('goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    for (final (dx, half) in [(245.0, 'a'), (-185.0, 'b')]) {
      testWidgets('rail canvas dark $half $tag',
          (t) => shot(t, sz, Brightness.dark, dx, 'timeline_rails_${half}_dark'));
      testWidgets('rail canvas light $half $tag',
          (t) => shot(t, sz, Brightness.light, dx, 'timeline_rails_${half}_light'));
    }
  }
}
