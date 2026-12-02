import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/logic/agent_face.dart';
import 'package:reev_session_pane/src/logic/fill_growth.dart';
import 'package:reev_session_pane/src/logic/fresh_fills.dart';
import 'package:reev_session_pane/src/logic/march_light.dart';
import 'package:reev_session_pane/src/logic/status_dots.dart';
import 'package:reev_session_pane/src/logic/stream_chevrons.dart';
import 'package:reev_session_pane/src/logic/svg_num.dart';
import 'package:reev_session_pane/src/logic/timeline_arcs.dart';
import 'package:reev_session_pane/src/logic/timeline_geometry.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/timeline_tracks.dart';
import 'package:reev_session_pane/src/logic/typewriter_pen.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';

TimelineStation st(String id, {int track = 0}) => TimelineStation(
      id: id,
      naming: PhaseNaming(id: id),
      pills: const [],
      status: null,
      visited: false,
      rounds: 0,
      onLoop: false,
      track: track,
    );

WorkflowTimelineModel model({
  required List<TimelineStation> stations,
  List<TimelineRail> rails = const [],
  List<TimelineBand> bands = const [],
  List<TimelineFill> fills = const [],
}) =>
    WorkflowTimelineModel(
      stations: stations,
      rails: rails,
      arcs: const [],
      bands: bands,
      runningIndex: null,
      live: false,
      fills: fills,
    );

void main() {
  group('svgNum', () {
    test('JS template parity: integers bare, fractions shortest round-trip', () {
      expect(svgNum(136.0), '136');
      expect(svgNum(-0.0), '0');
      expect(svgNum(1.3), '1.3');
      expect(svgNum(0.30000000000000004), '0.30000000000000004');
      expect(svgNum(136), '136');
    });
  });

  group('streamChevronPaths', () {
    // Strings produced by the port once, verified against the TS expressions
    // by hand, then pinned as regression values.
    test('right: three glyphs 5px apart, pointing right', () {
      expect(streamChevronPaths(100, 24, StreamDirection.right), [
        'M93.7,20.8 L96.3,24 L93.7,27.2',
        'M98.7,20.8 L101.3,24 L98.7,27.2',
        'M103.7,20.8 L106.3,24 L103.7,27.2',
      ]);
    });

    test('left: same spread, mirrored, pointing left', () {
      expect(streamChevronPaths(100, 24, StreamDirection.left), [
        'M106.3,20.8 L103.7,24 L106.3,27.2',
        'M101.3,20.8 L98.7,24 L101.3,27.2',
        'M96.3,20.8 L93.7,24 L96.3,27.2',
      ]);
    });

    test('down: the spine pair, pointing down', () {
      expect(streamChevronPaths(10, 50, StreamDirection.down, 2), [
        'M6.8,46.2 L10,48.8 L13.2,46.2',
        'M6.8,51.2 L10,53.8 L13.2,51.2',
      ]);
    });

    test('box: long axis along the flow', () {
      expect(streamChevronBox(StreamDirection.right), (width: 18.4, height: 8.4));
      expect(streamChevronBox(StreamDirection.down, 2), (width: 8.4, height: 13.4));
    });
  });

  group('timelineRailPieces', () {
    const flat = TimelineLayout(rowY: [24], capY: 24, pillsTop: 40, inset: 0, banded: false);

    test('plain: lamp + 8 to lamp - 8; a stream breaks mid-span', () {
      final pieces = timelineRailPieces(
        model(stations: [st('a'), st('b'), st('c')], rails: [
          TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
          TimelineRail(from: 1, to: 2, ink: TimelineInk.march, kind: TimelineRailKind.stream),
        ]),
        flat,
      );
      expect(pieces.length, 2);
      expect(pieces[0].key, '0>1');
      expect(pieces[0].d, 'M25,24 H201');
      expect(pieces[0].start, (x: 25.0, y: 24.0));
      expect(pieces[0].end, (x: 201.0, y: 24.0));
      expect(pieces[1].kind, RailPieceKind.stream);
      expect(pieces[1].d, 'M217,24 H294 M316,24 H393');
      expect(pieces[1].chevrons, (x: 305.0, y: 24.0));
    });

    test('banded: fork climbs, merge lands, twin is not drawn', () {
      final band = TimelineBand(from: 1, to: 3, pred: 0, join: 4, tracks: [
        const TimelineTrack(
            stations: [1, 2], entry: TimelineInk.faint, exit: TimelineInk.strong),
        const TimelineTrack(
            stations: [3], entry: TimelineInk.strong, exit: TimelineInk.faint),
      ]);
      const layout =
          TimelineLayout(rowY: [40, 16], capY: 52, pillsTop: 70, inset: 0, banded: true);
      final pieces = timelineRailPieces(
        model(stations: [st('a'), st('b'), st('c'), st('d', track: 1), st('e')], bands: [
          band
        ], rails: [
          TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
          TimelineRail(from: 1, to: 2, ink: TimelineInk.strong),
          TimelineRail(from: 1, to: 3, ink: TimelineInk.strong, kind: TimelineRailKind.fork),
          TimelineRail(from: 1, to: 3, ink: TimelineInk.faint, kind: TimelineRailKind.twin),
          TimelineRail(from: 3, to: 4, ink: TimelineInk.faint, kind: TimelineRailKind.merge),
          TimelineRail(from: 2, to: 4, ink: TimelineInk.strong),
        ]),
        layout,
      );
      // The twin says "parallel" only; the fork and merge already drew it.
      expect(pieces.map((p) => p.key), ['0>1', '1>2', '1>3', '3>4', '2>4']);
      final fork = pieces[2];
      expect(fork.kind, RailPieceKind.fork);
      expect(fork.d, 'M176,40 Q184,40 184,32 V24 Q184,16 192,16 H585');
      final merge = pieces[3];
      expect(merge.kind, RailPieceKind.merge);
      expect(merge.d, 'M601,16 H750 Q758,16 758,24 V32 Q758,40 766,40');
      // Main line through the band: one straight line on the lowest row.
      expect(pieces[4].d, 'M409,40 H777');
    });

    test('cold band: grows its own tail, stub, fork and merge', () {
      final cold = TimelineBand(from: 0, to: 2, tracks: [
        const TimelineTrack(
            stations: [0, 1], entry: TimelineInk.faint, exit: TimelineInk.strong),
        const TimelineTrack(
            stations: [2], entry: TimelineInk.strong, exit: TimelineInk.faint),
      ]);
      const layout =
          TimelineLayout(rowY: [40, 16], capY: 52, pillsTop: 70, inset: 0, banded: true);
      final pieces = timelineRailPieces(
        model(stations: [st('a'), st('b'), st('c', track: 1)], bands: [cold], rails: [
          TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
        ]),
        layout,
      );
      expect(pieces.map((p) => p.key), ['tail:0', 'fork:0:1', 'stub:2', 'merge:2:1', '0>1']);
      expect(pieces[0].d, 'M0,40 H9');
      expect(pieces[0].ink, TimelineInk.faint);
      expect(pieces[1].d, 'M4,40 Q12,40 12,32 V24 Q12,16 20,16 H393');
      expect(pieces[1].ink, TimelineInk.strong);
      expect(pieces[2].d, 'M217,40 H564');
      expect(pieces[2].ink, TimelineInk.strong);
      expect(pieces[3].d, 'M409,16 H550 Q558,16 558,24 V32 Q558,40 566,40');
      expect(pieces[3].ink, TimelineInk.faint);
      expect(pieces[4].d, 'M25,40 H201');
    });
  });

  group('timelineArcPieces', () {
    const flat = TimelineLayout(rowY: [24], capY: 24, pillsTop: 40, inset: 0, banded: false);

    test('marching back edge: strong stroke, light cut 6px short', () {
      final pieces = timelineArcPieces(
        [TimelineArc(from: 2, to: 0, lane: 0, ink: TimelineInk.march, air: 0)],
        const [],
        [st('a'), st('b'), st('c')],
        flat,
      );
      final arc = pieces.single;
      expect(arc.key, '2-0-0');
      expect(arc.strokeInk, TimelineInk.strong);
      expect(arc.d, 'M401,17 V6 Q401,-2 393,-2 H25 Q17,-2 17,6 V15');
      expect(arc.marchD, 'M401,17 V6 Q401,-2 393,-2 H25 Q17,-2 17,6 V9');
      expect(arc.marchFrom, (x: 401.0, y: 17.0));
      expect(arc.marchTo, (x: 17.0, y: 9.0));
    });

    test('stream arc: broken level run, chevrons along the direction', () {
      final pieces = timelineArcPieces(
        [TimelineArc(from: 3, to: 1, lane: 1, ink: TimelineInk.faint, air: 0, stream: true)],
        const [],
        [st('a'), st('b'), st('c'), st('d')],
        flat,
      );
      final arc = pieces.single;
      expect(arc.d, 'M593,17 V-8 Q593,-16 585,-16 H412 M390,-16 H217 Q209,-16 209,-8 V15');
      expect(arc.chevrons, (x: 401.0, y: -16.0));
      expect(arc.chevronDirection, StreamDirection.left);
      // A stream never stacks the march light: its ink lives on the chevrons.
      expect(arc.marchD, isNull);
    });

    test('arc terminal slots separate parallel ends by 10px', () {
      final arcs = [
        TimelineArc(from: 0, to: 2, lane: 0, ink: TimelineInk.faint, air: 0),
        TimelineArc(from: 0, to: 3, lane: 1, ink: TimelineInk.faint, air: 0),
      ];
      final pieces = timelineArcPieces(arcs, const [], [st('a'), st('b'), st('c'), st('d')], flat);
      // Two takeoffs on station 0, far end to the right, the LOWEST lane
      // outermost (lamp centre 17): lane 0 at +5, lane 1 at -5.
      expect(pieces[0].d, startsWith('M22,'));
      expect(pieces[1].d, startsWith('M12,'));
    });
  });

  group('fillGrowth', () {
    test('a new fill head plus a station delta is a growth', () {
      final m = model(
        stations: [st('a'), st('b'), st('c'), st('d'), st('e')],
        fills: [
          const TimelineFill(holeId: 'h1', name: 'one', from: 1, to: 2),
          const TimelineFill(holeId: 'h2', name: 'two', from: 3, to: 4),
        ],
      );
      final growth = fillGrowth((stations: 3, fills: const ['h1']), m)!;
      expect(growth.after, 4);
      expect(growth.shift, 2 * stationPitch);
    });

    test('no new head or no delta: no slide', () {
      final m = model(
        stations: [st('a'), st('b')],
        fills: [const TimelineFill(holeId: 'h1', name: 'one', from: 0, to: 1)],
      );
      expect(fillGrowth((stations: 2, fills: const ['h1']), m), isNull);
      expect(fillGrowth((stations: 3, fills: const []), m), isNull);
    });
  });

  group('typewriter pen', () {
    const blank = PenState(visible: 0, shown: []);

    test('an empty draft does nothing (the React #185 guard)', () {
      expect(penNext(blank, const [], const [], false).step, PenStep.settled);
    });

    test('reveal, write letter by letter, then idle', () {
      var step = penNext(blank, const ['plan'], const [], false);
      expect(step.step, PenStep.revealNow);
      var pen = penRevealTick(step.state);
      expect(pen.visible, 1);
      expect(pen.shown, [0]);
      for (var i = 1; i <= 4; i++) {
        step = penNext(pen, const ['plan'], const ['plan'], false);
        expect(step.step, PenStep.write);
        pen = penWriteTick(step.state);
        expect(pen.shown, [i]);
      }
      expect(penNext(pen, const ['plan'], const ['plan'], false).step, PenStep.settled);
      expect(pen.idle(const ['plan'], false), true);
    });

    test('a finished station reveals the next after the gap', () {
      const pen = PenState(visible: 1, shown: [4]);
      final step = penNext(pen, const ['plan', 'build'], const ['plan', 'build'], false);
      expect(step.step, PenStep.reveal);
    });

    test('a name that shrank pulls the pen back to the common prefix', () {
      const pen = PenState(visible: 2, shown: [4, 3]);
      final step = penNext(pen, const ['pla', 'build'], const ['plan', 'build'], false);
      expect(step.step, PenStep.reconciled);
      expect(step.state.shown, [3, 3]);
      expect(step.state.visible, 2);
    });

    test('fewer stations trim the pen', () {
      const pen = PenState(visible: 2, shown: [4, 5]);
      final step = penNext(pen, const ['plan'], const ['plan', 'build'], false);
      expect(step.step, PenStep.reconciled);
      expect(step.state.visible, 1);
      expect(step.state.shown, [4]);
    });

    test('reduced motion: a revealed station counts as fully written', () {
      const pen = PenState(visible: 1, shown: [0]);
      final step = penNext(pen, const ['plan', 'build'], const ['plan', 'build'], true);
      expect(step.step, PenStep.reveal);
      expect(penShownOf(pen, const ['plan'], true), [4]);
    });
  });

  group('fresh fills', () {
    const fills = [
      (holeId: 'a', filledAt: 9000),
      (holeId: 'b', filledAt: 7999),
      (holeId: 'c', filledAt: null),
    ];

    test('fresh strictly inside two seconds of filledAt', () {
      expect(freshFillsAt(fills, 10000), {'a'});
      expect(freshFillsAt(fills, 10999), {'a'});
      expect(freshFillsAt(fills, 11000), isEmpty);
    });

    test('one timer empties the set at the latest expiry', () {
      expect(freshFillsExpireInMs(fills, 10000), 1000);
      expect(freshFillsExpireInMs(fills, 11000), isNull);
    });
  });

  group('status dots', () {
    test('STATUS_DOT vocabulary', () {
      expect(statusDot(StepRunStatus.done).shape, LampShape.solid);
      expect(statusDot(StepRunStatus.done).colorRole, LampColorRole.success);
      expect(statusDot(StepRunStatus.failed).shape, LampShape.halo);
      expect(statusDot(StepRunStatus.failed).colorRole, LampColorRole.destructive);
      expect(statusDot(StepRunStatus.pending).shape, LampShape.ring);
      expect(statusDot(StepRunStatus.running).colorRole, LampColorRole.warning);
      expect(statusDot(StepRunStatus.running).pulsing, true);
    });

    test('hole lamps: dashed ring, warning only while waiting, never pulsing', () {
      const open = TimelineHole(siteId: 'h1', state: TimelineHoleState.open);
      const waiting = TimelineHole(siteId: 'h1', state: TimelineHoleState.waiting);
      const filled = TimelineHole(siteId: 'h1', state: TimelineHoleState.filled);
      final openLamp = stationLamp(StepRunStatus.running, open);
      expect(openLamp.shape, LampShape.dashedRing);
      expect(openLamp.colorRole, LampColorRole.foregroundSubtlest);
      expect(openLamp.steadyGlow, false);
      final waitingLamp = stationLamp(null, waiting);
      expect(waitingLamp.colorRole, LampColorRole.warning);
      expect(waitingLamp.steadyGlow, true);
      expect(waitingLamp.pulsing, false);
      // A filled hole is an ordinary lamp again.
      expect(stationLamp(StepRunStatus.running, filled).pulsing, true);
    });

    test('run status derives from the step vocabulary; stopped stays neutral', () {
      expect(runStatusDot(RunStatus.errored).colorRole, LampColorRole.destructive);
      expect(runStatusDot(RunStatus.stopped).shape, LampShape.ring);
      expect(runStatusTextRole(RunStatus.running), LampColorRole.warning);
      expect(runStatusTextRole(RunStatus.stopped), LampColorRole.foregroundSubtlest);
      expect(draftFeedbackDot(open: true).colorRole, LampColorRole.warning);
      expect(draftFeedbackDot(open: false).shape, LampShape.ring);
    });
  });

  group('agent face', () {
    test('the nine-colour ring by index, cycling from the tenth', () {
      expect(agentColor(0, 'x'), faceColors[0]);
      expect(agentColor(9, 'x'), faceColors[0]);
      expect(agentColor(-1, 'x'), faceColors[8]);
      expect(agentColor(null, 'x'), avatarColor('x'));
    });

    test('name hash: deterministic, on the palette', () {
      expect(avatarColor('writer'), avatarColor('writer'));
      expect(faceColors, contains(avatarColor('writer')));
      expect(avatarColor('writer') == avatarColor('reader'), isNotNull);
    });

    test('status defines the base expression', () {
      expect(faceState(StepRunStatus.running), FaceState.scanning);
      expect(faceState(StepRunStatus.done), FaceState.content);
      expect(faceState(StepRunStatus.failed), FaceState.sad);
      expect(faceState(null), FaceState.waiting);
      expect(baseExpression[FaceState.waiting], EyeExpression.dots);
      expect(baseExpression[FaceState.scanning], EyeExpression.pill);
    });
  });

  group('march light', () {
    test('gradient along x; same-x paths run along y', () {
      expect(marchLightSpec((x: 10, y: 5), (x: 20, y: 5)).alongY, false);
      expect(marchLightSpec((x: 10, y: 5), (x: 10, y: 20)).alongY, true);
      expect(marchLightFullStop, 0.8);
    });
  });
}
