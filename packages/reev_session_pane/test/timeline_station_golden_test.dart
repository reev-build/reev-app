import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/timeline_geometry.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_ledge.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/ledge.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/station_rows.dart';

TimelineStation st(
  String id, {
  int track = 0,
  StepRunStatus? status,
  TimelineHole? hole,
  int rounds = 0,
  bool onLoop = false,
}) =>
    TimelineStation(
      id: id,
      naming: PhaseNaming(id: id),
      pills: const [],
      status: status,
      visited: status != null,
      rounds: rounds,
      onLoop: onLoop,
      track: track,
      hole: hole,
    );

/// The station layer in one static frame: a non-banded station row (march
/// light, dashed rail into a waiting hole, stream rail with chevrons, tail
/// stub), both ledges (left with a twin pair and a +n count, right with a
/// stub), a banded lamps + platform section, and the scrollbar.
Widget stationCanvas(BuildContext context, {required bool arabic}) {
  final names = arabic
      ? const ['البحث', 'صياغة المخطط', 'المراجعة', 'النشر']
      : const ['Research', 'Draft outline', 'Review', 'Ship'];
  final rowStations = [
    st('a', status: StepRunStatus.done),
    st('b', status: StepRunStatus.running, rounds: 2, onLoop: true),
    st('c',
        status: StepRunStatus.pending,
        hole: const TimelineHole(siteId: 'hole-1', state: TimelineHoleState.waiting)),
    st('d'),
  ];
  final rails = {
    railKey(0, 1): TimelineRail(from: 0, to: 1, ink: TimelineInk.march),
    railKey(1, 2):
        TimelineRail(from: 1, to: 2, ink: TimelineInk.strong, dashed: true),
    railKey(2, 3): TimelineRail(
        from: 2, to: 3, ink: TimelineInk.faint, kind: TimelineRailKind.stream),
  };
  final ledgeStations = [
    for (var i = 0; i < 8; i++)
      st('l$i', status: i.isEven ? StepRunStatus.done : StepRunStatus.failed),
  ];
  final ledgeRails = {
    railKey(0, 1): TimelineRail(from: 0, to: 1, ink: TimelineInk.faint),
    railKey(1, 2): TimelineRail(
        from: 1, to: 2, ink: TimelineInk.faint, kind: TimelineRailKind.twin),
    railKey(2, 3): TimelineRail(from: 2, to: 3, ink: TimelineInk.faint),
    railKey(3, 4): TimelineRail(from: 3, to: 4, ink: TimelineInk.faint),
    railKey(5, 6): TimelineRail(from: 5, to: 6, ink: TimelineInk.march),
    railKey(6, 7): TimelineRail(from: 6, to: 7, ink: TimelineInk.faint),
  };
  final bandStations = [
    st('b0', status: StepRunStatus.done),
    st('b1', status: StepRunStatus.running),
    st('b2', track: 1, status: StepRunStatus.failed),
    st('b3'),
  ];
  final bandNames =
      arabic ? const ['خطة', 'تنفيذ', 'تحقق', 'تقرير'] : const ['Plan', 'Execute', 'Verify', 'Report'];
  const bandLayout = TimelineLayout(
      rowY: [128, 104], capY: 140, pillsTop: 152, inset: 24, banded: true);
  // The timeline content stays LTR under ar: the original's viewport math
  // reads physical scrollLeft, so only the text inside the heads is
  // bidi-aware (INFERRED from use-timeline-viewport.ts).
  return Directionality(
    textDirection: TextDirection.ltr,
    child: SizedBox(
      width: 880,
      height: 190,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
        WorkflowStationRow(
          stations: rowStations,
          rails: rails,
          fullNames: names,
          folded: const {},
          titleOf: (s) => '${s.id} title',
          top: 16,
          width: 3 * stationPitch + stationWidth + tailStubWidth,
          tailStub: TimelineTailStub.open,
        ),
        WorkflowLedge(
          side: LedgeSide.left,
          indexes: const [0, 1, 2, 3],
          stations: ledgeStations,
          rails: ledgeRails,
          stubWidth: 18,
          top: 56,
          nameOf: (i) => 'Station $i',
          onSelect: (_) {},
        ),
        WorkflowLedge(
          side: LedgeSide.right,
          indexes: const [6, 7],
          stations: ledgeStations,
          rails: ledgeRails,
          stubWidth: 12,
          top: 56,
          nameOf: (i) => 'Station $i',
          onSelect: (_) {},
        ),
        WorkflowTimelineLamps(
          stations: bandStations,
          layout: bandLayout,
          folded: const {},
        ),
        WorkflowStationPlatform(
          stations: bandStations,
          layout: bandLayout,
          fullNames: bandNames,
          folded: const {},
          titleOf: (s) => '${s.id} title',
        ),
          const Positioned(
            left: 0,
            right: 0,
            bottom: 8,
            child: _ScrollbarDemo(),
          ),
        ],
      ),
    ),
  );
}

class _ScrollbarDemo extends StatelessWidget {
  const _ScrollbarDemo();

  @override
  Widget build(BuildContext context) {
    return WorkflowTimelineScrollbar(
      scrollLeft: 140,
      clientWidth: 380,
      scrollWidth: 820,
      scrolling: false,
      visible: true,
      onScrollTo: (_) {},
    );
  }
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(WidgetTester t, Size sz, Brightness b, bool arabic,
      double dx, String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: arabic ? const Locale('ar') : const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: Scaffold(
          body: Center(
            child: ClipRect(
              child: OverflowBox(
                maxWidth: 880,
                child: Transform.translate(
                  offset: Offset(dx, 0),
                  child: Builder(
                      builder: (context) =>
                          stationCanvas(context, arabic: arabic)),
                ),
              ),
            ),
          ),
        ),
      ),
    ));
    // Let the ledge lamps' land animation finish.
    await t.pump(const Duration(milliseconds: 500));
    await expectLater(
        find.byKey(const Key('shot')),
        matchesGoldenFile(
            'goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    final dxLeft = (880 - sz.width) / 2;
    for (final (dx, half) in [(dxLeft, 'a'), (-dxLeft, 'b')]) {
      testWidgets(
          'station layer dark $half $tag',
          (t) => shot(
              t, sz, Brightness.dark, false, dx, 'timeline_station_${half}_dark'));
      testWidgets(
          'station layer light $half $tag',
          (t) => shot(t, sz, Brightness.light, false, dx,
              'timeline_station_${half}_light'));
      testWidgets(
          'station layer ar dark $half $tag',
          (t) => shot(t, sz, Brightness.dark, true, dx,
              'timeline_station_${half}_ar_dark'));
    }
  }
}
