import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

const captureKey = Key('capture');

Widget app(Widget child) => appIn(child, TextDirection.ltr);

Widget appIn(Widget child, TextDirection dir) => RepaintBoundary(
      key: captureKey,
      child: MaterialApp(
        theme: ReevTheme.zaiLight(),
        debugShowCheckedModeBanner: false,
        home: Directionality(
            textDirection: dir, child: Scaffold(body: child)),
      ),
    );

/// The direction the chevron at [icon] actually paints, measured from the frame
/// it draws into rather than from the IconData.
Future<AxisDirection> paintedChevron(WidgetTester t, Finder icon) async {
  final box = t.getRect(icon).inflate(2);
  final origin = t.getTopLeft(find.byKey(captureKey));
  final boundary = t.renderObject<RenderRepaintBoundary>(find.byKey(captureKey));
  late ByteData frame;
  late int width;
  await t.runAsync(() async {
    final image = await boundary.toImage();
    frame = (await image.toByteData(format: ui.ImageByteFormat.rawRgba))!;
    width = image.width;
  });
  return glyphPointsIn(frame, width, box.shift(-origin));
}

ReevSubagentRun run({String sessionId = ''}) => ReevSubagentRun(
      id: 'run-1',
      name: 'Explore the auth flow',
      state: ReevRunState.running,
      contextPct: 12,
      tokensLabel: '12.4k',
      sessionId: sessionId,
    );

ReevSubagentsLabels labels() => ReevSubagentsLabels(
      activeTitle: 'Active subagents',
      settingsTitle: 'Context management',
      thresholdTitle: 'Context threshold',
      thresholdHint: 'hint',
      actionTitle: 'At the threshold',
      compactTitle: 'Compact early',
      compactBody: 'body',
      handoffTitle: 'Close and hand off',
      handoffBody: 'body',
      offTitle: 'Off',
      offBody: 'body',
      maxDepthTitle: 'Max nesting depth',
      maxDepthHint: 'hint',
      decreaseLabel: 'Decrease',
      increaseLabel: 'Increase',
      stopLabel: 'Stop',
      handoffLabel: 'Hand off',
      stopConfirmTitle: 'Stop this subagent?',
      stopConfirmBody: (n) => '$n stops now.',
      stopConfirmAction: 'Stop',
      stopConfirmCancel: 'Cancel',
      contextLabel: 'Context used',
      tokensCaption: 'Tokens',
      overThreshold: 'Over threshold',
      stateRunning: 'Running',
      stateStopping: 'Stopping',
      stateStopped: 'Stopped',
      stateHandedOff: 'Handed off',
      stateDone: 'Done',
      stateFailed: 'Failed',
      emptyTitle: 'No active subagents',
      errorTitle: 'Could not load subagents',
      retryLabel: 'Retry',
      offlineLabel: 'Offline',
      formatPercent: (p) => '$p%',
      formatNumber: (n) => '$n',
    );

/// d211: a row opens its child chat when the run carries a childSessionId, and
/// shows no affordance at all when it does not (a dead tap target is worse
/// than none).
void main() {
  testWidgets('a run with a child session opens it on tap', (t) async {
    String? opened;
    await t.pumpWidget(app(ReevSubagentsPage(
      state: ReevViewState.content,
      labels: labels(),
      policy: const ReevSubagentPolicy(),
      runs: [run(sessionId: 'child-1')],
      onOpen: (id) => opened = id,
    )));
    await t.pump();
    expect(find.byKey(const Key('subagent-run-open')), findsOneWidget);
    await t.tap(find.byKey(const Key('subagent-run-open')));
    await t.pump();
    expect(opened, 'child-1');
  });

  testWidgets('a run without a child session is not tappable', (t) async {
    await t.pumpWidget(app(ReevSubagentsPage(
      state: ReevViewState.content,
      labels: labels(),
      policy: const ReevSubagentPolicy(),
      runs: [run()],
      onOpen: (_) {},
    )));
    await t.pump();
    expect(find.byKey(const Key('subagent-run-open')), findsNothing);
  });

  // d211 follow-up: the row picked chevron_left for Arabic by direction, on an
  // icon that already mirrors itself for a right-to-left layout, so the arrow
  // pointed back the way the row came. The constant was right in English and
  // the drawing was wrong in Arabic, so this asserts the pixels; both
  // directions are measured in one run, which is the control on the
  // measurement itself.
  testWidgets('the open chevron points along the reading direction', (t) async {
    for (final dir in [TextDirection.ltr, TextDirection.rtl]) {
      final arabic = dir == TextDirection.rtl;
      await t.pumpWidget(appIn(
        ReevSubagentsPage(
          state: ReevViewState.content,
          labels: labels(),
          policy: const ReevSubagentPolicy(),
          runs: [run(sessionId: 'child-1')],
          onOpen: (_) {},
        ),
        dir,
      ));
      await t.pump();
      expect(
          await paintedChevron(
              t, find.byKey(const ValueKey('subagent-open-chevron'))),
          arabic ? AxisDirection.left : AxisDirection.right,
          reason: 'the row opens forwards, so the chevron points '
              '${arabic ? 'left' : 'right'} in '
              '${arabic ? 'Arabic' : 'English'}');
    }
  });
}
