import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/workflow_timeline.dart';

TimelineStation st(
  String id,
  String name, {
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
      track: 0,
      hole: hole,
    );

/// The whole composition in one static frame: ten stations (past the fold on
/// every phone viewport), march + dashed + faint rails, one filled hole with
/// its frame and head, one waiting hole, an open tail stub, both ledges and
/// the band mask at rest.
WorkflowTimelineModel goldenModel({required bool arabic}) {
  final names = arabic
      ? const [
          'البحث',
          'صياغة المخطط',
          'المراجعة',
          'تدقيق الحقائق',
          'المراجعة القانونية',
          'الصور',
          'التنسيق',
          'الترجمة',
          'فحص الجودة',
          'النشر',
        ]
      : const [
          'Research',
          'Draft outline',
          'Review',
          'Fact check',
          'Legal pass',
          'Images',
          'Layout',
          'Translate',
          'QA sweep',
          'Ship',
        ];
  final stations = [
    for (var i = 0; i < 10; i++)
      st(
        's$i',
        names[i],
        status: i == 0 || i == 1
            ? StepRunStatus.done
            : i == 2
                ? StepRunStatus.running
                : i == 3
                    ? StepRunStatus.pending
                    : null,
        pills: i == 1 || i == 2 ? 2 : 1,
        hole: i == 1
            ? const TimelineHole(
                siteId: 'hole-1', state: TimelineHoleState.filled)
            : i == 4
                ? const TimelineHole(
                    siteId: 'hole-2', state: TimelineHoleState.waiting)
                : null,
      ),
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
    fills: [
      TimelineFill(
          holeId: 'hole-1',
          name: arabic ? 'تمريرة التصميم' : 'Design pass',
          from: 1,
          to: 3),
    ],
    tailStub: TimelineTailStub.open,
  );
}

void main() {
  const sizes = [Size(390, 844), Size(412, 915), Size(430, 932)];

  Future<void> shot(
      WidgetTester t, Size sz, Brightness b, bool arabic, String name) async {
    t.view.physicalSize = Size(sz.width * 2.75, sz.height * 2.75);
    t.view.devicePixelRatio = 2.75;
    addTearDown(t.view.reset);
    final model = goldenModel(arabic: arabic);
    await t.pumpWidget(RepaintBoundary(
      key: const Key('shot'),
      child: MaterialApp(
        debugShowCheckedModeBanner: false,
        locale: arabic ? const Locale('ar') : const Locale('en'),
        supportedLocales: const [Locale('en'), Locale('ar')],
        localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
        theme: b == Brightness.dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
        home: MediaQuery(
          data: MediaQueryData(size: sz),
          child: Scaffold(
            body: Center(
              // The timeline content stays LTR under ar: the original's
              // viewport math reads physical scrollLeft (z8's INFERRED).
              child: Directionality(
                textDirection: TextDirection.ltr,
                child: SizedBox(
                  width: sz.width,
                  height: timelineHeight(model),
                  child: WorkflowTimeline(
                    model: model,
                    onSelectStation: (_) {},
                    onOpenFill: (_) {},
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    ));
    // Let the fill frame's draw-on and the ledge lamps' land finish.
    await t.pump();
    await t.pump(const Duration(milliseconds: 900));
    await expectLater(
        find.byKey(const Key('shot')),
        matchesGoldenFile(
            'goldens/${name}_${sz.width.toInt()}x${sz.height.toInt()}.png'));
  }

  for (final sz in sizes) {
    final tag = '${sz.width.toInt()}x${sz.height.toInt()}';
    testWidgets('composition dark $tag',
        (t) => shot(t, sz, Brightness.dark, false, 'timeline_composition_dark'));
    testWidgets(
        'composition light $tag',
        (t) => shot(
            t, sz, Brightness.light, false, 'timeline_composition_light'));
    testWidgets(
        'composition ar dark $tag',
        (t) => shot(
            t, sz, Brightness.dark, true, 'timeline_composition_ar_dark'));
  }
}
