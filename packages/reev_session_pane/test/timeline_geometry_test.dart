import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/timeline_frames.dart';
import 'package:reev_session_pane/src/logic/timeline_geometry.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';

List<TimelineStation> stationsOf(int n) => buildWorkflowTimeline(
      WorkflowGraph(
        phases: [for (var i = 0; i < n; i++) WorkflowPhase(id: 'p$i', name: 'n$i')],
      ),
      null,
    ).stations;

TimelineArc arc(int from, int to, int lane, {int air = 0}) =>
    TimelineArc(from: from, to: to, lane: lane, ink: TimelineInk.faint, air: air);

void main() {
  group('geometry', () {
    test('constants and x helpers', () {
      expect(stationPitch, 192);
      expect(timelineWidth(0), 0);
      expect(timelineWidth(3), 552);
      expect(timelineWidth(3, inset: 12, tail: true), 604);
      expect(stationX(2), 384);
      expect(stationX(2, 12), 396);
      expect(lampX(2), 401);
    });

    test('layout without bands or arcs falls back to one rail row', () {
      final l = timelineLayout(const [], const []);
      expect(l.rowY, [18]);
      expect(l.capY, 18);
      expect(l.pillsTop, 38);
      expect(l.inset, 0);
      expect(l.banded, false);
      final h = timelineLayout(const [], const [], true);
      expect(h.rowY, [42]);
      expect(h.pillsTop, 62);
    });

    test('layout with one arc lane', () {
      final l = timelineLayout([arc(2, 0, 0)], const []);
      expect(l.rowY, [34]);
      expect(l.pillsTop, 54);
      final two = timelineLayout([arc(2, 0, 0), arc(3, 0, 1)], const []);
      expect(two.rowY, [48]);
    });

    test('banded layout: two tracks, platform row, inset when band starts at 0', () {
      const band = TimelineBand(from: 0, to: 1, tracks: [
        TimelineTrack(stations: [0], entry: TimelineInk.faint, exit: TimelineInk.faint),
        TimelineTrack(stations: [1], entry: TimelineInk.faint, exit: TimelineInk.faint),
      ]);
      final l = timelineLayout(const [], const [band]);
      expect(l.rowY, [42, 18]);
      expect(l.capY, 66);
      expect(l.pillsTop, 86);
      expect(l.inset, 12);
      expect(l.banded, true);
      expect(bandForkX(band), 4);
      expect(bandMergeX(band), stationX(1) + 168 + 6);
      const joined = TimelineBand(from: 2, to: 3, join: 4, pred: 1, tracks: []);
      expect(bandForkX(joined), 384 - 16);
      expect(bandMergeX(joined), 768 - 10);
      expect(bandAt(const [band], 1), same(band));
      expect(bandAt(const [band], 2), isNull);
    });

    test('arc terminal slots: single ends stay on the lamp centre', () {
      final off = arcTerminalOffsets([arc(2, 0, 0)], const [], stationsOf(3));
      expect(off.takeoff, [0]);
      expect(off.landing, [0]);
    });

    test('arc terminal slots: two landings split, lowest lane outermost', () {
      final off = arcTerminalOffsets([arc(2, 0, 0), arc(3, 0, 1)], const [], stationsOf(4));
      expect(off.landing, [5, -5]);
      expect(off.takeoff, [0, 0]);
    });

    test('arc terminal slots: left-facing end sits left of right-facing', () {
      // station 1: lands arc from 3 (far end right) and takes off toward 0 (far end left).
      final off = arcTerminalOffsets([arc(3, 1, 0), arc(1, 0, 0)], const [], stationsOf(4));
      expect(off.takeoff[1], -5);
      expect(off.landing[0], 5);
    });
  });

  group('frames', () {
    test('framePath is one clockwise stroke on half pixels', () {
      const box = FrameBox(x0: 0, y0: 12, x1: 200, y1: 100, start: 21);
      expect(
        framePath(box),
        'M21,12.5 H191.5 Q199.5,12.5 199.5,20.5 V91.5 Q199.5,99.5 191.5,99.5 '
        'H8.5 Q0.5,99.5 0.5,91.5 V20.5 Q0.5,12.5 8.5,12.5 H21',
      );
    });

    test('framePath without start begins after the top-left radius; radius shrinks in tiny boxes', () {
      expect(framePath(const FrameBox(x0: 0, y0: 0, x1: 100, y1: 50)).startsWith('M8.5,0.5'), true);
      final tiny = framePath(const FrameBox(x0: 0, y0: 0, x1: 6, y1: 6));
      expect(tiny.startsWith('M3,0.5'), true);
    });

    test('headed fill frame: x spans columns +-8, y from head centre to below pills', () {
      final stations = stationsOf(3);
      final layout = timelineLayout(const [], const [], true);
      final frames = timelineFrames(
        fills: const [TimelineFill(holeId: 'hole#00000001', name: 'f', from: 1, to: 2, filledAt: 9)],
        stations: stations,
        layout: layout,
        columnHeight: (i) => i == 1 ? 38 : 0,
        height: 200,
        width: 560,
        inset: 0,
        parents: const {},
      );
      expect(frames.length, 1);
      expect(frames.single.filledAt, 9);
      final b = frames.single.box;
      expect(b.x0, 184);
      expect(b.x1, 560); // 384+168+8 = 560, clamped to width
      expect(b.y0, 12);
      expect(b.y1, 62 + 38 + 8);
      expect(b.start, 192 + 17);
    });

    test('no pills: frame ends 4px below the rail row; frame clamps to canvas', () {
      final layout = timelineLayout(const [], const [], true);
      final frames = timelineFrames(
        fills: const [TimelineFill(holeId: 'hole#00000001', name: 'f', from: 0, to: 0)],
        stations: stationsOf(1),
        layout: layout,
        columnHeight: (_) => 0,
        height: 200,
        width: 500,
        inset: 0,
        parents: const {},
      );
      expect(frames.single.box.x0, 0);
      expect(frames.single.box.y1, 58);
    });

    test('nested same-start frames inset 4 per layer', () {
      const outer = 'hole#00000001', inner = 'hole#00000002';
      final fills = [
        const TimelineFill(holeId: outer, name: 'o', from: 0, to: 2),
        const TimelineFill(holeId: inner, name: 'i', from: 0, to: 1),
      ];
      final frames = timelineFrames(
        fills: fills,
        stations: stationsOf(3),
        layout: timelineLayout(const [], const [], true),
        columnHeight: (_) => 30,
        height: 300,
        width: 1000,
        inset: 12,
        parents: const {inner: outer},
      );
      final o = frames[0].box, i = frames[1].box;
      expect(i.x0 - o.x0 + 0, 4 + (stationX(0, 12) - 8) - (stationX(0, 12) - 8));
      expect(i.y1, o.y1 - 4);
      expect(fillDepthOf(inner, fills, const {inner: outer}), 1);
      expect(fillDepthOf(outer, fills, const {inner: outer}), 0);
    });

    test('headless fill mark frames its own column from the top-left', () {
      const id = 'hole#0000000a';
      final model = buildWorkflowTimeline(
        WorkflowGraph(
          steps: const [],
          phases: const [WorkflowPhase(id: 'p1', name: 'a'), WorkflowPhase(id: id, name: 'h')],
          phaseEdges: const [WorkflowPhaseEdge(from: 'p1', to: id)],
        ),
        null,
      );
      expect(model.stations[1].hole!.state, TimelineHoleState.filled);
      final marks = fillMarksOf(model.stations, model.fills);
      expect(marks.single.index, 1);
      final layout = timelineLayout(model.arcs, model.bands, false);
      final frames = timelineFrames(
        fills: model.fills,
        stations: model.stations,
        layout: layout,
        columnHeight: (_) => 0,
        height: 100,
        width: 400,
        inset: 0,
        parents: const {},
      );
      expect(frames.single.holeId, id);
      expect(frames.single.box.start, isNull);
      expect(frames.single.box.y0, 18 - 12 - 4);
    });

    test('legend gaps skip unmeasured rows', () {
      expect(legendGaps([(left: 20, width: 0), (left: 30, width: 50)]), [(x: 26.0, width: 58.0)]);
    });

    test('spine frame box', () {
      final headed = spineFrameBox(top: 10, bottom: 100, width: 300, depth: 1, headed: true);
      expect((headed.x0, headed.x1, headed.y0, headed.y1, headed.start), (12, 284, 22, 104, 21));
      final plain = spineFrameBox(top: 10, bottom: 100, width: 300, depth: 0, headed: false);
      expect((plain.x0, plain.x1, plain.y0, plain.y1, plain.start), (8, 288, 12, 98, null));
    });
  });
}
