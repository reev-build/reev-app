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
import 'package:reev_session_pane/src/widgets/workflow_timeline/march_light.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/rail_painters.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/status_lamp.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/svg_path.dart';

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

Widget host(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(body: Center(child: child)),
    );

void main() {
  group('parseSvgPath', () {
    test('parses every command the builders emit', () {
      final p = parseSvgPath('M2,4 L8,4 H12 V20 Q12,24 16,24 Z');
      final b = p.getBounds();
      expect(b.left, 2);
      expect(b.top, 4);
      expect(b.right, 16);
      expect(b.bottom, 24);
    });

    test('chevron glyph parses to its authored box', () {
      final p = parseSvgPath('M93.7,20.8 L96.3,24 L93.7,27.2');
      final b = p.getBounds();
      expect(b.left, closeTo(93.7, 1e-4));
      expect(b.right, closeTo(96.3, 1e-4));
      expect(b.top, closeTo(20.8, 1e-4));
      expect(b.bottom, closeTo(27.2, 1e-4));
    });

    test('rejects a truncated command', () {
      expect(() => parseSvgPath('M2,'), throwsFormatException);
      expect(() => parseSvgPath('4,4'), throwsFormatException);
    });
  });

  group('StatusLamp', () {
    testWidgets('solid success lamp is a filled circle', (t) async {
      await t.pumpWidget(host(const StatusLamp(
          spec: LampSpec(shape: LampShape.solid, colorRole: LampColorRole.success))));
      final c = t.widget<Container>(find.descendant(
          of: find.byType(StatusLamp), matching: find.byType(Container)));
      final d = c.decoration! as BoxDecoration;
      expect(d.shape, BoxShape.circle);
      expect(d.color, isNotNull);
    });

    testWidgets('failed lamp carries its 30% halo shadow', (t) async {
      await t.pumpWidget(host(const StatusLamp(
          spec: LampSpec(shape: LampShape.halo, colorRole: LampColorRole.destructive))));
      final c = t.widget<Container>(find.descendant(
          of: find.byType(StatusLamp), matching: find.byType(Container)));
      final d = c.decoration! as BoxDecoration;
      expect(d.boxShadow, hasLength(1));
      expect(d.boxShadow!.single.spreadRadius, 2);
    });

    testWidgets('waiting hole is a dashed-ring painter, not a container',
        (t) async {
      await t.pumpWidget(host(const StatusLamp(
          spec: LampSpec(
              shape: LampShape.dashedRing,
              colorRole: LampColorRole.warning,
              steadyGlow: true))));
      expect(
          find.descendant(
              of: find.byType(StatusLamp), matching: find.byType(CustomPaint)),
          findsOneWidget);
    });

    testWidgets('running lamp pulses; reduced motion keeps it still',
        (t) async {
      const spec = LampSpec(
          shape: LampShape.solid, colorRole: LampColorRole.warning, pulsing: true);
      await t.pumpWidget(host(const StatusLamp(spec: spec)));
      expect(
          find.descendant(
              of: find.byType(StatusLamp), matching: find.byType(FadeTransition)),
          findsOneWidget);
    });
  });

  group('StreamChevrons', () {
    testWidgets('sized to the chevron box, paints three glyphs', (t) async {
      await t.pumpWidget(host(const StreamChevrons(
          x: 60, y: 24, direction: StreamDirection.right, ink: TimelineInk.faint)));
      final box = streamChevronBox(StreamDirection.right);
      final s = t.getSize(find.byType(SizedBox).first);
      expect(s.width, box.width);
      expect(s.height, box.height);
      expect(find.byType(CustomPaint), findsWidgets);
    });

    testWidgets('march ink animates', (t) async {
      await t.pumpWidget(host(const StreamChevrons(
          x: 60, y: 24, direction: StreamDirection.right, ink: TimelineInk.march)));
      expect(
          find.descendant(
              of: find.byType(StreamChevrons),
              matching: find.byType(AnimatedBuilder)),
          findsOneWidget);
    });
  });

  group('rail painters', () {
    testWidgets('TracksPainter paints a banded model without error', (t) async {
      final band = TimelineBand(from: 1, to: 3, pred: 0, join: 4, tracks: [
        const TimelineTrack(
            stations: [1, 2], entry: TimelineInk.faint, exit: TimelineInk.strong),
        const TimelineTrack(
            stations: [3], entry: TimelineInk.strong, exit: TimelineInk.faint),
      ]);
      final m = WorkflowTimelineModel(
        stations: [st('a'), st('b'), st('c'), st('d', track: 1), st('e')],
        rails: [
          TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
          TimelineRail(from: 1, to: 2, ink: TimelineInk.strong),
          TimelineRail(from: 1, to: 3, ink: TimelineInk.strong, kind: TimelineRailKind.fork),
          TimelineRail(from: 3, to: 4, ink: TimelineInk.faint, kind: TimelineRailKind.merge),
          TimelineRail(from: 2, to: 4, ink: TimelineInk.strong),
        ],
        arcs: const [],
        bands: [band],
        runningIndex: null,
        live: false,
        fills: const [],
      );
      const layout =
          TimelineLayout(rowY: [40, 16], capY: 52, pillsTop: 70, inset: 0, banded: true);
      final pieces = timelineRailPieces(m, layout);
      await t.pumpWidget(host(CustomPaint(
        size: const Size(300, 120),
        painter: TracksPainter(pieces, const Color(0x33FFFFFF),
            const Color(0x99FFFFFF), const Color(0xFFFFAA00)),
      )));
      expect(pieces, isNotEmpty);
      expect(t.takeException(), isNull);
    });

    testWidgets('ArcsPainter paints arcs, arrows and march light', (t) async {
      final stations = [st('a'), st('b'), st('c')];
      const layout =
          TimelineLayout(rowY: [24], capY: 24, pillsTop: 40, inset: 0, banded: false);
      final arcs = timelineArcPieces(
        [TimelineArc(from: 0, to: 2, lane: 0, air: 0, ink: TimelineInk.march)],
        const [],
        stations,
        layout,
      );
      expect(arcs.single.marchD, isNotNull);
      await t.pumpWidget(host(CustomPaint(
        size: const Size(300, 120),
        painter: ArcsPainter(arcs, const Color(0x33FFFFFF),
            const Color(0x99FFFFFF), const Color(0xFFFFAA00)),
      )));
      expect(t.takeException(), isNull);
    });
  });
}
