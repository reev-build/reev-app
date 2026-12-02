import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/status_dots.dart';
import 'package:reev_session_pane/src/logic/timeline_geometry.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_ledge.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/ledge.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/march_light.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/station_meta.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/station_rows.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/status_lamp.dart';

TimelineStation st(String id, {int track = 0, StepRunStatus? status, TimelineHole? hole}) =>
    TimelineStation(
      id: id,
      naming: PhaseNaming(id: id),
      pills: const [],
      status: status,
      visited: status != null,
      rounds: 0,
      onLoop: false,
      track: track,
      hole: hole,
    );

Widget wrap(Widget child, {Brightness brightness = Brightness.dark}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: brightness == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
    home: Scaffold(
      body: SizedBox(width: 900, height: 400, child: Stack(children: [child])),
    ),
  );
}

void main() {
  group('StationHead', () {
    testWidgets('renders name, tooltip title, and fires onSelect', (t) async {
      var tapped = 0;
      await t.pumpWidget(wrap(StationHead(
        station: st('a', status: StepRunStatus.done),
        name: 'Research',
        title: 'Research · done',
        onSelect: () => tapped++,
      )));
      expect(find.text('Research'), findsOneWidget);
      final tooltip = t.widget<Tooltip>(find.byType(Tooltip).first);
      expect(tooltip.message, 'Research · done');
      await t.tap(find.text('Research'));
      expect(tapped, 1);
    });

    testWidgets('without onSelect there is no InkWell (taps bubble)', (t) async {
      await t.pumpWidget(wrap(StationHead(
        station: st('a', status: StepRunStatus.done),
        name: 'Research',
        title: 'Research · done',
      )));
      expect(find.byType(InkWell), findsNothing);
    });

    testWidgets('waiting hole renders waiting meta, filled renders mark', (t) async {
      await t.pumpWidget(wrap(Column(children: [
        StationHead(
          station: st('w', status: StepRunStatus.pending, hole: const TimelineHole(siteId: 'h1', state: TimelineHoleState.waiting)),
          name: 'Draft',
          title: 'Draft',
        ),
        StationHead(
          station: st('f', status: StepRunStatus.done, hole: const TimelineHole(siteId: 'h2', state: TimelineHoleState.filled)),
          name: 'Filled',
          title: 'Filled',
        ),
      ])));
      expect(find.byType(HoleWaitingMeta), findsOneWidget);
      expect(find.byType(HoleFillMark), findsOneWidget);
    });

    testWidgets('no meta earns no gap (empty meta is not an item)', (t) async {
      await t.pumpWidget(wrap(StationHead(
        station: st('a', status: StepRunStatus.done),
        name: 'Plain',
        title: 'Plain',
      )));
      expect(find.byType(StationMeta), findsNothing);
    });
  });

  group('StationRailSegment', () {
    testWidgets('stream rail shows chevrons and never a march light', (t) async {
      await t.pumpWidget(wrap(Row(children: [
        Expanded(
            child: StationRailSegment(
                rail: TimelineRail(
                    from: 0,
                    to: 1,
                    ink: TimelineInk.march,
                    kind: TimelineRailKind.stream))),
      ])));
      expect(find.byType(StreamChevrons), findsOneWidget);
    });

    testWidgets('march rail overlays a march light, plain rail does not', (t) async {
      await t.pumpWidget(wrap(Row(children: [
        Expanded(
            child: StationRailSegment(
                rail: TimelineRail(from: 0, to: 1, ink: TimelineInk.march))),
        Expanded(
            child: StationRailSegment(
                rail: TimelineRail(from: 1, to: 2, ink: TimelineInk.faint))),
      ])));
      // One MarchLightPainter (custom paint) on the marching segment only.
      final paints = t
          .widgetList<CustomPaint>(find.byType(CustomPaint))
          .where((p) => p.painter is MarchLightPainter);
      expect(paints.length, 1);
    });
  });

  group('WorkflowStationRow', () {
    final stations = [
      st('a', status: StepRunStatus.done),
      st('b', status: StepRunStatus.running),
      st('c'),
    ];

    testWidgets('renders one cell per station, names, rail segments, tail stub',
        (t) async {
      await t.pumpWidget(wrap(WorkflowStationRow(
        stations: stations,
        rails: {
          railKey(0, 1): TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
          railKey(1, 2): TimelineRail(
              from: 1, to: 2, ink: TimelineInk.faint, dashed: true),
        },
        fullNames: const ['Alpha', 'Beta', 'Gamma'],
        folded: const {},
        titleOf: (s) => s.id,
        top: 10,
        width: 2 * stationPitch + stationWidth + tailStubWidth,
        tailStub: TimelineTailStub.open,
      )));
      expect(find.text('Alpha'), findsOneWidget);
      expect(find.text('Gamma'), findsOneWidget);
      expect(find.byType(StatusLamp), findsNWidgets(3));
      expect(find.byType(StationRailSegment), findsNWidgets(2));
      expect(find.byType(TimelineTailStubSegment), findsOneWidget);
    });

    testWidgets('folded station hides lamp and head but keeps its rail', (t) async {
      await t.pumpWidget(wrap(WorkflowStationRow(
        stations: stations,
        rails: {
          railKey(0, 1): TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
        },
        fullNames: const ['Alpha', 'Beta', 'Gamma'],
        folded: const {1},
        titleOf: (s) => s.id,
        top: 10,
        width: 2 * stationPitch + stationWidth,
      )));
      final foldOpacity = t.widgetList<Opacity>(find.byType(Opacity)).firstWhere(
          (o) => o.opacity == 0 || o.opacity == 1,
          orElse: () => throw StateError('none'));
      // At least one Opacity is fully transparent (the folded cell face).
      expect(t.widgetList<Opacity>(find.byType(Opacity)).any((o) => o.opacity == 0),
          isTrue);
      expect(foldOpacity, isNotNull);
      expect(find.byType(StationRailSegment), findsNWidgets(2));
    });

    testWidgets('draft writes only the penned prefix and draws a caret', (t) async {
      await t.pumpWidget(wrap(WorkflowStationRow(
        stations: stations,
        rails: const {},
        fullNames: const ['Alpha', 'Beta', 'Gamma'],
        folded: const {},
        titleOf: (s) => s.id,
        top: 10,
        width: 2 * stationPitch + stationWidth,
        draft: true,
        penShown: const [5, 2, 0],
        penIdle: true,
      )));
      expect(find.text('Alpha'), findsOneWidget);
      expect(find.text('Be'), findsOneWidget);
      expect(find.byType(TypewriterCaret), findsOneWidget);
    });
  });

  group('WorkflowTimelineLamps / WorkflowStationPlatform', () {
    const layout = TimelineLayout(
        rowY: [86, 62], capY: 98, pillsTop: 116, inset: 24, banded: true);
    final stations = [
      st('a', status: StepRunStatus.done),
      st('b', track: 1, status: StepRunStatus.failed),
    ];

    testWidgets('lamps sit on their track rows; folded are transparent',
        (t) async {
      await t.pumpWidget(wrap(WorkflowTimelineLamps(
        stations: stations,
        layout: layout,
        folded: const {1},
      )));
      expect(find.byType(StatusLamp), findsNWidgets(2));
      final positioned = t
          .widgetList<Positioned>(find.byType(Positioned))
          .where((p) => p.left != null)
          .toList();
      expect(positioned.first.top, 86 - 5);
      expect(positioned[1].top, 62 - 5);
      expect(t.widgetList<Opacity>(find.byType(Opacity)).any((o) => o.opacity == 0),
          isTrue);
    });

    testWidgets('platform places heads on the platform row', (t) async {
      await t.pumpWidget(wrap(WorkflowStationPlatform(
        stations: stations,
        layout: layout,
        fullNames: const ['Alpha', 'Beta'],
        folded: const {},
        titleOf: (s) => s.id,
      )));
      expect(find.text('Alpha'), findsOneWidget);
      final positioned = t
          .widgetList<Positioned>(find.byType(Positioned))
          .where((p) => p.top != null)
          .first;
      expect(positioned.top, layout.capY - platformRow / 2);
    });
  });

  group('WorkflowLedge', () {
    final stations = [
      for (var i = 0; i < 6; i++) st('s$i', status: StepRunStatus.done),
    ];

    testWidgets('left ledge: >3 folded shows 3 lamps and a +n count', (t) async {
      await t.pumpWidget(wrap(WorkflowLedge(
        side: LedgeSide.left,
        indexes: const [0, 1, 2, 3],
        stations: stations,
        rails: {
          railKey(3, 4): TimelineRail(from: 3, to: 4, ink: TimelineInk.faint),
        },
        stubWidth: 24,
        top: 10,
        nameOf: (i) => 'Station $i',
        onSelect: (_) {},
      )));
      expect(find.text('+1'), findsOneWidget);
      expect(find.byType(StatusLamp), findsNWidgets(3));
    });

    testWidgets('tapping a ledge lamp selects its station index', (t) async {
      int? picked;
      await t.pumpWidget(wrap(WorkflowLedge(
        side: LedgeSide.right,
        indexes: const [4, 5],
        stations: stations,
        rails: const {},
        stubWidth: 0,
        top: 10,
        nameOf: (i) => 'Station $i',
        onSelect: (i) => picked = i,
      )));
      await t.tap(find.byType(InkWell).first);
      expect(picked, 4);
    });

    testWidgets('twin rail between folded stations draws two lines', (t) async {
      await t.pumpWidget(wrap(LedgeSegment(
        rail: TimelineRail(
            from: 1, to: 2, ink: TimelineInk.faint, kind: TimelineRailKind.twin),
        width: 6,
      )));
      final size = t.getSize(find.byType(LedgeSegment));
      expect(size.width, 6);
      // Two 1px containers inside.
      expect(
          find.descendant(
              of: find.byType(LedgeSegment), matching: find.byType(Container)),
          findsNWidgets(2));
    });
  });

  group('WorkflowTimelineScrollbar', () {
    testWidgets('no thumb without overflow', (t) async {
      await t.pumpWidget(wrap(WorkflowTimelineScrollbar(
        scrollLeft: 0,
        clientWidth: 400,
        scrollWidth: 400,
        scrolling: false,
        visible: true,
        onScrollTo: (_) {},
      )));
      expect(find.byType(AnimatedOpacity), findsNothing);
    });

    testWidgets('thumb drag scrolls by the viewport/content ratio', (t) async {
      double? scrolled;
      await t.pumpWidget(wrap(Align(
        alignment: Alignment.bottomCenter,
        child: WorkflowTimelineScrollbar(
          scrollLeft: 100,
          clientWidth: 200,
          scrollWidth: 600,
          scrolling: true,
          visible: true,
          onScrollTo: (v) => scrolled = v,
        ),
      )));
      final thumb = find.byType(GestureDetector).last;
      await t.drag(thumb, const Offset(30, 0));
      // ratio = 600/200 = 3 → 100 + 30*3 = 190.
      expect(scrolled, 190);
    });

    testWidgets('track tap pages by one viewport', (t) async {
      double? scrolled;
      await t.pumpWidget(wrap(Align(
        alignment: Alignment.bottomCenter,
        child: WorkflowTimelineScrollbar(
          scrollLeft: 0,
          clientWidth: 200,
          scrollWidth: 600,
          scrolling: true,
          visible: true,
          onScrollTo: (v) => scrolled = v,
        ),
      )));
      // Tap near the right end of the track: page forward by clientWidth.
      await t.tapAt(t.getBottomRight(find.byType(AnimatedOpacity)) -
          const Offset(4, 4));
      expect(scrolled, 200);
    });
  });
}
