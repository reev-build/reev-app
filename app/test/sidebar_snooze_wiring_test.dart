import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';

/// The row's tap, from the hub's index summary to the id the command sends.
/// The badge decides whether the tap exists from these fields
/// (reevInteractionBadgePresentation), so a field dropped here is a tap that
/// stops existing for a prompt that can be snoozed.
Widget _wrap(Widget child) => MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      debugShowCheckedModeBanner: false,
      home: Scaffold(body: child),
    );

Map<String, dynamic> _summary({required String kind, String? tool, String? state}) => {
      'sessionId': 's1',
      'title': 'A session with a prompt',
      'status': 'running',
      'pendingInteraction': {
        'interactionId': 'ask-9',
        'kind': kind,
        if (tool != null) 'toolName': tool,
        if (state != null)
          'autoResolution': {
            'state': state,
            'startedAt': 0,
            if (state != 'snoozed') ...{'visibleAt': 60000, 'deadlineAt': 300000},
            if (state == 'snoozed') 'snoozedAt': 61000,
          },
      },
    };

ReevInteractionBadgePresentation _asTheRowSeesIt(SidebarTask t) =>
    reevInteractionBadgePresentation(
      kind: t.interactionKind,
      toolName: t.interactionToolName,
      hasAutoResolution: t.autoResolutionState != null,
      autoResolutionState: t.autoResolutionState,
      visibleAtMs: t.countdownVisibleAtMs,
      deadlineAtMs: t.countdownDeadlineAtMs,
      nowMs: 120000,
    )!;

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a waiting question carries the id the tap sends, and its label', (tester) async {
    await tester.pumpWidget(_wrap(const SizedBox()));
    await tester.pumpAndSettle();
    final ctx = tester.element(find.byType(SizedBox));
    final calls = <String>[];
    final task = taskOf(_summary(kind: 'userInput', tool: 'AskUserQuestion', state: 'visibleCountdown'),
        ctx,
        onSnooze: (sessionId, interactionId) async {
          calls.add('$sessionId/$interactionId');
          return true;
        });
    expect(task.interactionId, 'ask-9');
    expect(task.interactionToolName, 'AskUserQuestion');
    expect(task.autoResolutionState, 'visibleCountdown');
    // The catalog's own words for the reference's taskList.stopCountdown.
    expect(task.snoozeLabel, ctx.r.taskListStopCountdown);
    expect(_asTheRowSeesIt(task).canSnooze, isTrue);

    expect(await task.onSnoozeCountdown!('ask-9'), isTrue);
    expect(calls, ['s1/ask-9'], reason: 'the row sends the session it belongs to');
  });

  testWidgets('a permission carries the id and still cannot be snoozed', (tester) async {
    await tester.pumpWidget(_wrap(const SizedBox()));
    await tester.pumpAndSettle();
    final ctx = tester.element(find.byType(SizedBox));
    final task = taskOf(_summary(kind: 'permission', tool: 'Bash'), ctx, onSnooze: (_, __) async => true);
    expect(task.interactionId, 'ask-9');
    final p = _asTheRowSeesIt(task);
    expect(p.kind, ReevInteractionKind.permission);
    expect(p.canSnooze, isFalse);
  });

  testWidgets('an already-snoozed question cannot be snoozed again', (tester) async {
    await tester.pumpWidget(_wrap(const SizedBox()));
    await tester.pumpAndSettle();
    final ctx = tester.element(find.byType(SizedBox));
    final task = taskOf(_summary(kind: 'userInput', tool: 'AskUserQuestion', state: 'snoozed'), ctx,
        onSnooze: (_, __) async => true);
    final p = _asTheRowSeesIt(task);
    expect(p.kind, ReevInteractionKind.userInput);
    expect(p.canSnooze, isFalse);
    expect(p.countdownProgress, isNull);
  });

  testWidgets('a row with no transport has no callback, so the glyph stays a mark',
      (tester) async {
    await tester.pumpWidget(_wrap(const SizedBox()));
    await tester.pumpAndSettle();
    final ctx = tester.element(find.byType(SizedBox));
    final task = taskOf(_summary(kind: 'userInput', tool: 'AskUserQuestion', state: 'visibleCountdown'), ctx);
    expect(task.onSnoozeCountdown, isNull);
    expect(_asTheRowSeesIt(task).canSnooze, isTrue,
        reason: 'the prompt could be snoozed; this row just has nothing to send it with');
  });
}
