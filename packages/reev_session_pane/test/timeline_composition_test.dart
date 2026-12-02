import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/ledge.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/station_rows.dart'
    show FillSlideShift, WorkflowStationRow;
import 'package:reev_session_pane/src/widgets/workflow_timeline/workflow_timeline.dart';

TimelineStation st(
  String id,
  String name, {
  int track = 0,
  StepRunStatus? status,
  TimelineHole? hole,
  int pills = 1,
}) =>
    TimelineStation(
      id: id,
      naming: PhaseNaming(id: id, name: name),
      pills: [
        for (var i = 0; i < pills; i++)
          TimelinePill(
            key: '$id@$i',
            lane: LaneRef(
                id: 'lane-$i', laneClass: LaneClass.agent, name: 'Agent ${i + 1}'),
            laneClass: LaneClass.agent,
            status: status,
            stepIds: const ['s1'],
          ),
      ],
      status: status,
      visited: status != null,
      rounds: 0,
      onLoop: false,
      track: track,
      hole: hole,
    );

/// Ten stations, one waiting hole, one settled fill, tail stub: wide enough
/// to overflow every phone viewport.
WorkflowTimelineModel fixtureModel({bool draft = false}) {
  final stations = [
    st('s0', 'Research', status: StepRunStatus.done),
    st('s1', 'Draft outline',
        status: StepRunStatus.done,
        pills: 2,
        hole: const TimelineHole(
            siteId: 'hole-1', state: TimelineHoleState.filled)),
    st('s2', 'Review', status: StepRunStatus.running, pills: 2),
    st('s3', 'Fact check', status: StepRunStatus.pending),
    st('s4', 'Legal pass',
        hole: const TimelineHole(
            siteId: 'hole-2', state: TimelineHoleState.waiting)),
    st('s5', 'Images'),
    st('s6', 'Layout'),
    st('s7', 'Translate'),
    st('s8', 'QA sweep'),
    st('s9', 'Ship'),
  ];
  return WorkflowTimelineModel(
    stations: stations,
    rails: [
      for (var i = 0; i < 9; i++)
        TimelineRail(
            from: i,
            to: i + 1,
            ink: i < 2
                ? TimelineInk.march
                : i == 3
                    ? TimelineInk.strong
                    : TimelineInk.faint,
            dashed: i == 3),
    ],
    arcs: const [],
    bands: const [],
    runningIndex: 2,
    live: true,
    draft: draft ? (agents: 2) : null,
    fills: const [
      TimelineFill(holeId: 'hole-1', name: 'Design pass', from: 1, to: 3),
    ],
    tailStub: TimelineTailStub.open,
  );
}

Widget host(Widget child,
        {Size size = const Size(390, 844),
        Brightness brightness = Brightness.dark,
        Locale locale = const Locale('en')}) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      theme: brightness == Brightness.dark
          ? ReevTheme.zaiDark()
          : ReevTheme.zaiLight(),
      home: MediaQuery(
        data: MediaQueryData(size: size),
        child: Scaffold(
          body: Center(child: child),
        ),
      ),
    );

Widget timelineBox(WorkflowTimelineModel model,
        {void Function(TimelineStation)? onSelectStation,
        void Function(TimelineFill)? onOpenFill,
        Size size = const Size(390, 844)}) =>
    SizedBox(
      width: size.width,
      height: timelineHeight(model),
      child: WorkflowTimeline(
        model: model,
        onSelectStation: onSelectStation,
        onOpenFill: onOpenFill,
      ),
    );

void main() {
  testWidgets('composition renders all station heads and taps select',
      (t) async {
    TimelineStation? selected;
    await t.pumpWidget(host(
        timelineBox(fixtureModel(), onSelectStation: (s) => selected = s)));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Research'), findsOneWidget);
    // 'QA sweep' is folded: its only render is the right ledge entry.
    expect(find.text('QA sweep'), findsOneWidget);
    await t.tap(find.text('Research'));
    expect(selected?.id, 's0');
  });

  testWidgets('fills: head renders and opens on tap', (t) async {
    TimelineFill? opened;
    await t.pumpWidget(
        host(timelineBox(fixtureModel(), onOpenFill: (f) => opened = f)));
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Design pass'), findsOneWidget);
    await t.tap(find.text('Design pass'));
    expect(opened?.holeId, 'hole-1');
  });

  testWidgets('fold: offscreen stations fold into ledges; a ledge tap flies '
      'the camera to that station', (t) async {
    await t.pumpWidget(host(timelineBox(fixtureModel())));
    await t.pump(const Duration(milliseconds: 600));
    final ledges =
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).toList();
    expect(ledges.length, 2);
    // Before any scroll: everything folds to the right, nothing to the left.
    expect(ledges.first.indexes, isEmpty);
    expect(ledges.last.indexes, isNotEmpty);
    // The original's selectFolded only flies the camera; it does not select.
    // Folded station heads stay in the scrolled content (the mask erases
    // them visually), so tap a ledge LAMP (a tooltip-wrapped dot).
    final lamp = find.descendant(
      of: find.byType(WorkflowLedge).last,
      matching: find.byType(Tooltip),
    );
    expect(lamp, findsWidgets);
    await t.tap(lamp.first);
    // The 300ms flight needs a first frame to start its ticker, then time.
    await t.pump();
    await t.pump(const Duration(milliseconds: 600));
    // After the flight the view moved: some stations now fold left.
    final after =
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).toList();
    expect(after.first.indexes, isNotEmpty);
  });

  testWidgets('scrollbar drag scrolls the viewport', (t) async {
    await t.pumpWidget(host(timelineBox(fixtureModel())));
    await t.pump(const Duration(milliseconds: 600));
    expect(
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).first.indexes,
        isEmpty);
    final bar = find.byType(WorkflowTimelineScrollbar);
    expect(bar, findsOneWidget);
    // Drag from inside the thumb (at rest it hugs the leading bottom edge),
    // not the track: a track gesture is the original's page-tap, not a drag.
    await t.dragFrom(
        t.getBottomLeft(bar) + const Offset(24, -2), const Offset(220, 0));
    await t.pump();
    await t.pump(const Duration(milliseconds: 600));
    expect(
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).first.indexes,
        isNotEmpty);
  });

  testWidgets('arrow keys scroll the viewport from a focused station head',
      (t) async {
    await t.pumpWidget(host(
        timelineBox(fixtureModel(), onSelectStation: (_) {})));
    await t.pump(const Duration(milliseconds: 600));
    expect(
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).first.indexes,
        isEmpty);
    // The original handles arrows only when the key target is a station head
    // or ledge lamp, so unfocused arrows do nothing.
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pump();
    await t.pump(const Duration(milliseconds: 500));
    expect(
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).first.indexes,
        isEmpty);
    // Focus a head, then arrows page one station each.
    Focus.of(t.element(find.text('Research'))).requestFocus();
    await t.pump();
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pump();
    await t.pump(const Duration(milliseconds: 500));
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pump();
    await t.pump(const Duration(milliseconds: 500));
    expect(
        t.widgetList<WorkflowLedge>(find.byType(WorkflowLedge)).first.indexes,
        isNotEmpty);
  });


  testWidgets('fill growth: stations past the insert slide from -shift',
      (t) async {
    // Frame A: nine stations, no fill. Frame B: the fill lands and the
    // timeline grows by one station; fillGrowth gives after=3, shift=pitch.
    final modelA = WorkflowTimelineModel(
      stations: [
        for (var i = 0; i < 9; i++)
          st('s\$i', 'Station \$i',
              status: i < 2 ? StepRunStatus.done : null),
      ],
      rails: [
        for (var i = 0; i < 8; i++)
          TimelineRail(from: i, to: i + 1, ink: TimelineInk.faint),
      ],
      arcs: const [],
      bands: const [],
      runningIndex: null,
      live: true,
    );
    final stationsB = [
      for (var i = 0; i < 10; i++)
        st('s\$i', 'Station \$i',
            status: i < 2 ? StepRunStatus.done : null,
            hole: i == 3
                ? const TimelineHole(
                    siteId: 'hole-1', state: TimelineHoleState.filled)
                : null),
    ];
    final modelB = WorkflowTimelineModel(
      stations: stationsB,
      rails: [
        for (var i = 0; i < 9; i++)
          TimelineRail(from: i, to: i + 1, ink: TimelineInk.faint),
      ],
      arcs: const [],
      bands: const [],
      runningIndex: null,
      live: true,
      fills: const [
        TimelineFill(holeId: 'hole-1', name: 'Design pass', from: 1, to: 3),
      ],
    );
    await t.pumpWidget(host(timelineBox(modelA)));
    await t.pump(const Duration(milliseconds: 600));
    final active = find.byWidgetPredicate(
        (w) => w is FillSlideShift && w.slide != null);
    expect(active, findsNothing);

    await t.pumpWidget(host(timelineBox(modelB)));
    // First frame of the growth: cells past index 3 sit at -shift.
    await t.pump();
    final shifts = find.descendant(
        of: find.byType(WorkflowStationRow),
        matching: find.byWidgetPredicate(
            (w) => w is FillSlideShift && w.slide != null));
    expect(shifts, findsNWidgets(6)); // stations 4..9
    final firstDx = t
        .widgetList<Transform>(find.descendant(
            of: shifts, matching: find.byType(Transform)))
        .map((tr) => tr.transform.storage[12])
        .toList();
    expect(firstDx, isNotEmpty);
    expect(firstDx.every((dx) => dx < 0), isTrue);

    // 320ms later everything landed at 0.
    await t.pump(const Duration(milliseconds: 400));
    final landedDx = t
        .widgetList<Transform>(find.descendant(
            of: shifts, matching: find.byType(Transform)))
        .map((tr) => tr.transform.storage[12])
        .toList();
    expect(landedDx, isNotEmpty);
    expect(landedDx.every((dx) => dx == 0), isTrue);
  });

  testWidgets('draft: the typewriter reveals stations one by one', (t) async {
    await t.pumpWidget(host(timelineBox(fixtureModel(draft: true))));
    await t.pump(const Duration(milliseconds: 100));
    final early = find.text('Review').evaluate().isNotEmpty ||
        find.text('Ship').evaluate().isNotEmpty;
    expect(early, isFalse);
    // Let the pen finish (short names, 24ms per char + 120ms gaps).
    await t.pump(const Duration(seconds: 6));
    expect(find.text('Research'), findsOneWidget);
    expect(find.text('Review'), findsOneWidget);
  });
}
