import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/src/l10n/strings.dart';
import 'package:reev_session_pane/src/logic/timeline_holes.dart';
import 'package:reev_session_pane/src/logic/timeline_model.dart';
import 'package:reev_session_pane/src/logic/workflow_graph.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/agent_pill.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/lucide_icons.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/more_row.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/roster_parts.dart';
import 'package:reev_session_pane/src/widgets/workflow_timeline/station_meta.dart';
import 'package:reev_session_pane/src/logic/roster_model.dart';

Widget host(Widget child, [Locale locale = const Locale('en')]) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: GlobalMaterialLocalizations.delegates,
      home: Scaffold(body: Center(child: child)),
    );

TimelinePill pill(String key,
        {StepRunStatus? status, LaneClass lane = LaneClass.agent}) =>
    TimelinePill(
      key: key,
      lane: LaneRef(id: 'agent:$key', laneClass: lane),
      laneClass: lane,
      status: status,
      stepIds: const [],
      runtimeName: 'agent $key',
    );

TimelineStation station({bool onLoop = false, int rounds = 0, bool withFraction = false}) =>
    TimelineStation(
      id: 's',
      naming: PhaseNaming(id: 's'),
      pills: const [],
      status: null,
      visited: false,
      rounds: rounds,
      onLoop: onLoop,
      track: 0,
      fraction: withFraction ? (settled: 3, observed: 5) : null,
    );

void main() {
  group('PillStatusMark', () {
    testWidgets('pending and null render no mark', (t) async {
      await t.pumpWidget(host(const Column(children: [
        PillStatusMark(status: null),
        PillStatusMark(status: StepRunStatus.pending),
      ])));
      expect(find.byType(LucideIcon), findsNothing);
      expect(find.byType(SpinningLoader), findsNothing);
    });

    testWidgets('running spins, done checks, failed crosses', (t) async {
      await t.pumpWidget(host(const Column(children: [
        PillStatusMark(status: StepRunStatus.running),
        PillStatusMark(status: StepRunStatus.done),
        PillStatusMark(status: StepRunStatus.failed),
      ])));
      expect(find.byType(SpinningLoader), findsOneWidget);
      final glyphs = t
          .widgetList<LucideIcon>(find.byType(LucideIcon))
          .map((i) => i.glyph)
          .toList();
      expect(glyphs, containsAllInOrder([
        LucideGlyph.loaderCircle,
        LucideGlyph.circleCheck,
        LucideGlyph.circleX,
      ]));
    });
  });

  group('WorkflowAgentPill', () {
    testWidgets('open pill is a button that fires onOpen', (t) async {
      var opened = 0;
      await t.pumpWidget(host(WorkflowAgentPill(
        name: 'researcher',
        laneClass: LaneClass.agent,
        status: StepRunStatus.done,
        open: WorkflowAgentPillOpen(onOpen: () => opened++, label: 'Open'),
      )));
      await t.tap(find.byType(WorkflowAgentPill));
      expect(opened, 1);
    });

    testWidgets('hover swaps the status mark for the arrow', (t) async {
      await t.pumpWidget(host(WorkflowAgentPill(
        name: 'researcher',
        laneClass: LaneClass.agent,
        status: StepRunStatus.done,
        open: WorkflowAgentPillOpen(onOpen: () {}, label: 'Open'),
      )));
      LucideGlyph tailGlyph() => t
          .widgetList<LucideIcon>(find.byType(LucideIcon))
          .map((i) => i.glyph)
          .firstWhere((g) =>
              g == LucideGlyph.circleCheck || g == LucideGlyph.arrowUpRight);
      expect(tailGlyph(), LucideGlyph.circleCheck);
      final gesture =
          await t.createGesture(kind: PointerDeviceKind.mouse);
      await gesture.addPointer(location: Offset.zero);
      addTearDown(gesture.removePointer);
      await gesture.moveTo(t.getCenter(find.byType(WorkflowAgentPill)));
      await t.pump();
      expect(tailGlyph(), LucideGlyph.arrowUpRight);
    });

    testWidgets('workspace lane shows the terminal glyph', (t) async {
      await t.pumpWidget(host(const WorkflowAgentPill(
        name: 'build script',
        laneClass: LaneClass.workspace,
        status: StepRunStatus.running,
      )));
      expect(
          t.widgetList<LucideIcon>(find.byType(LucideIcon))
              .map((i) => i.glyph),
          contains(LucideGlyph.terminal));
    });
  });

  group('WorkflowMoreRow', () {
    final more = RosterMore(
      count: 7,
      failed: 2,
      deck: [pill('a'), pill('b', status: StepRunStatus.failed), pill('c')],
    );

    testWidgets('card form: deck, count, hidden failures, resting arrow',
        (t) async {
      await t.pumpWidget(host(WorkflowMoreRow(more: more, onOpen: () {})));
      expect(find.text('7 more'), findsOneWidget);
      expect(find.text('2'), findsOneWidget); // hidden failures
      expect(
          t.widgetList<LucideIcon>(find.byType(LucideIcon))
              .map((i) => i.glyph),
          containsAll([LucideGlyph.arrowUpRight, LucideGlyph.circleX]));
    });

    testWidgets('door form: tally while closed, chevron rotates when open',
        (t) async {
      const tally = <StepRunStatus, int>{
        StepRunStatus.done: 4,
        StepRunStatus.running: 1,
        StepRunStatus.failed: 2,
        StepRunStatus.pending: 0,
      };
      await t.pumpWidget(host(WorkflowMoreRow(
          more: more, onOpen: () {}, door: (open: false, tally: tally))));
      expect(find.byType(RosterTally), findsOneWidget);
      // no card-form hidden-failures chip or resting arrow in door form
      expect(
          t.widgetList<LucideIcon>(find.byType(LucideIcon)).map((i) => i.glyph),
          isNot(contains(LucideGlyph.arrowUpRight)));
      expect(
          t.widget<AnimatedRotation>(find.byType(AnimatedRotation)).turns, 0);
      await t.pumpWidget(host(WorkflowMoreRow(
          more: more, onOpen: () {}, door: (open: true, tally: tally))));
      expect(find.byType(RosterTally), findsNothing);
      expect(
          t.widget<AnimatedRotation>(find.byType(AnimatedRotation)).turns,
          0.5);
    });
  });

  group('RosterTally / RosterMeter', () {
    const counts = <StepRunStatus, int>{
      StepRunStatus.done: 5,
      StepRunStatus.running: 1,
      StepRunStatus.failed: 0,
      StepRunStatus.pending: 2,
    };
    testWidgets('zero counts are absent', (t) async {
      await t.pumpWidget(host(const RosterTally(counts: counts)));
      expect(find.text('5'), findsOneWidget);
      expect(find.text('1'), findsOneWidget);
      expect(find.text('2'), findsOneWidget);
      expect(find.text('0'), findsNothing);
    });

    testWidgets('meter has one segment per nonzero count', (t) async {
      await t.pumpWidget(host(const SizedBox(
          width: 100, child: RosterMeter(counts: counts))));
      expect(find.byType(Expanded), findsNWidgets(3));
    });
  });

  group('StationMeta', () {
    testWidgets('hidden without rounds and fraction', (t) async {
      await t.pumpWidget(host(StationMeta(station: station())));
      expect(find.byType(LucideIcon), findsNothing);
      expect(find.byType(Text), findsNothing);
    });

    testWidgets('rounds on a loop, fraction when observed', (t) async {
      await t.pumpWidget(host(
          StationMeta(station: station(onLoop: true, rounds: 3, withFraction: true))));
      expect(find.text('3'), findsOneWidget);
      expect(find.text('3/5'), findsOneWidget);
    });
  });

  group('hole parts', () {
    testWidgets('waiting meta only while waiting', (t) async {
      TimelineHole hole(TimelineHoleState state) =>
          TimelineHole(siteId: 'hole#12345678', state: state);
      await t.pumpWidget(host(Column(children: [
        HoleWaitingMeta(hole: hole(TimelineHoleState.waiting)),
        HoleWaitingMeta(hole: hole(TimelineHoleState.open)),
        const HoleWaitingMeta(hole: null),
      ])));
      expect(find.text('waiting'), findsOneWidget);
    });

    testWidgets('chip hides at zero, labels with the plural', (t) async {
      await t.pumpWidget(host(const HolesWaitingChip(count: 0)));
      expect(find.byType(HolesWaitingChip), findsOneWidget);
      expect(find.byType(LucideIcon), findsNothing);
      await t.pumpWidget(host(const HolesWaitingChip(count: 2)));
      expect(find.text('2 holes to fill'), findsOneWidget);
    });
  });

  group('strings', () {
    test('plural picks: en one/other, ar full CLDR ladder', () {
      final en = PaneStrings.forLocale(const Locale('en'));
      final ar = PaneStrings.forLocale(const Locale('ar'));
      expect(en.wfTimelineRounds(1), 'visited 1 time');
      expect(en.wfTimelineRounds(3), 'visited 3 times');
      expect(ar.wfTimelineRounds(0), 'تمت زيارته 0 مرة');
      expect(ar.wfTimelineRounds(1), 'تمت زيارته مرة واحدة');
      expect(ar.wfTimelineRounds(2), 'تمت زيارته مرتين');
      expect(ar.wfTimelineRounds(5), 'تمت زيارته 5 مرات');
      expect(ar.wfTimelineRounds(12), 'تمت زيارته 12 مرة');
      expect(en.wfDigestHoles(1), '1 hole to fill');
      expect(en.wfDigestHoles(4), '4 holes to fill');
      expect(ar.wfDigestHoles(2), 'فجوتان للملء');
      expect(ar.wfDigestHoles(11), '11 فجوة للملء');
    });

    test('bidi isolates wrap interpolated names in Arabic', () {
      final ar = PaneStrings.forLocale(const Locale('ar'));
      expect(ar.tf('chatToolCallWorkflowTimelineOpenAgent', {'name': 'x'}),
          'فتح نص محادثة \u2068x\u2069');
      expect(ar.tf('chatToolCallWorkflowTimelineOpenScript', {'phase': 'p'}),
          'فتح خطوات السكربت عند \u2068p\u2069');
    });
  });
}
