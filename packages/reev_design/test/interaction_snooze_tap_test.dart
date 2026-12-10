import 'dart:async';

import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// The badge's tap (reference TaskInteractionBadge.tsx:114-197): a button only
/// when the prompt is an Ask that is not already snoozed and a handler exists, a
/// 44dp target so a thumb can find it, one command per press, and a refusal that
/// re-arms rather than leaving a stop that never happened.
Widget _row({
  ReevInteractionKind kind = ReevInteractionKind.userInput,
  String? toolName = 'AskUserQuestion',
  String? state = 'visibleCountdown',
  String? interactionId = 'ask-1',
  Future<bool> Function(String interactionId)? onSnooze,
  String? snoozeLabel = 'Stop timer',
}) =>
    MaterialApp(
      theme: ReevTheme.zaiDark(),
      home: Scaffold(
        body: Center(
          child: SizedBox(
            width: 320,
            child: ReevSidebarTaskRow(
              title: 'A session waiting on a question',
              waiting: true,
              interactionKind: kind,
              interactionId: interactionId,
              interactionToolName: toolName,
              hasAutoResolution: state != null,
              autoResolutionState: state,
              countdownVisibleAtMs: 60000,
              countdownDeadlineAtMs: 300000,
              snoozeLabel: snoozeLabel,
              onSnoozeCountdown: onSnooze,
              onTap: () {},
            ),
          ),
        ),
      ),
    );

void main() {
  testWidgets('an Ask with a countdown carries a 44dp tap that sends its id',
      (tester) async {
    final sent = <String>[];
    await tester.pumpWidget(_row(onSnooze: (id) async {
      sent.add(id);
      return true;
    }));
    final tap = find.byType(ReevInteractionSnoozeTap);
    expect(tap, findsOneWidget);
    final size = tester.getSize(tap);
    expect(size.width, greaterThanOrEqualTo(40));
    expect(size.height, greaterThanOrEqualTo(40));
    await tester.tap(tap);
    await tester.pumpAndSettle();
    expect(sent, ['ask-1']);
  });

  testWidgets('a second press is dropped while the first is in flight, and a refusal re-arms it',
      (tester) async {
    final calls = <String>[];
    var settle = Completer<bool>();
    await tester.pumpWidget(_row(onSnooze: (id) {
      calls.add(id);
      return settle.future;
    }));
    final tap = find.byType(ReevInteractionSnoozeTap);
    await tester.tap(tap);
    await tester.pump();
    await tester.tap(tap);
    await tester.pump();
    expect(calls, ['ask-1'], reason: 'a double tap must not send two commands');

    // The engine refused: the tap arms again, so the row does not keep a stop
    // that never happened.
    settle.complete(false);
    await tester.pumpAndSettle();
    settle = Completer<bool>();
    await tester.tap(tap);
    await tester.pump();
    expect(calls, ['ask-1', 'ask-1']);
    settle.complete(true);
    await tester.pumpAndSettle();
  });

  testWidgets('an accepted press is not repeated', (tester) async {
    final calls = <String>[];
    await tester.pumpWidget(_row(onSnooze: (id) async {
      calls.add(id);
      return true;
    }));
    final tap = find.byType(ReevInteractionSnoozeTap);
    await tester.tap(tap);
    await tester.pumpAndSettle();
    await tester.tap(tap);
    await tester.pumpAndSettle();
    expect(calls, ['ask-1']);
  });

  testWidgets('a new prompt in the same row can be stopped too', (tester) async {
    // The guard is per prompt, not per widget: the next question arrives on the
    // same row, so the State that carried the first accepted press is reused and
    // must not stay latched. Without the reset the second tap does nothing at
    // all, not even a refusal - the row's own feature failing silently.
    final calls = <String>[];
    Future<bool> onSnooze(String id) async {
      calls.add(id);
      return true;
    }

    await tester.pumpWidget(_row(interactionId: 'ask-1', onSnooze: onSnooze));
    await tester.tap(find.byType(ReevInteractionSnoozeTap));
    await tester.pumpAndSettle();
    await tester.pumpWidget(_row(interactionId: 'ask-2', onSnooze: onSnooze));
    await tester.pumpAndSettle();
    await tester.tap(find.byType(ReevInteractionSnoozeTap));
    await tester.pumpAndSettle();
    expect(calls, ['ask-1', 'ask-2']);
  });

  testWidgets('a rebuild that is not a new prompt does not clear the guard',
      (tester) async {
    // The other half of the same rule: the reset is keyed on the prompt, so a
    // row that re-renders (a clock tick, a hover, a list rebuild) keeps its
    // latch and a double tap cannot become two commands.
    final calls = <String>[];
    var settle = Completer<bool>();
    Future<bool> onSnooze(String id) {
      calls.add(id);
      return settle.future;
    }

    await tester.pumpWidget(_row(interactionId: 'ask-1', onSnooze: onSnooze));
    await tester.tap(find.byType(ReevInteractionSnoozeTap));
    await tester.pump();
    await tester.pumpWidget(_row(interactionId: 'ask-1', onSnooze: onSnooze));
    await tester.pump();
    await tester.tap(find.byType(ReevInteractionSnoozeTap));
    await tester.pump();
    expect(calls, ['ask-1']);
    settle.complete(true);
    await tester.pumpAndSettle();
  });

  testWidgets('a permission and an already-snoozed question have no tap',
      (tester) async {
    await tester.pumpWidget(_row(kind: ReevInteractionKind.permission, onSnooze: (_) async => true));
    expect(find.byType(ReevInteractionSnoozeTap), findsNothing);
    expect(find.byType(ReevTaskInteractionGlyph), findsOneWidget,
        reason: 'the mark is still drawn, it just cannot be tapped');

    await tester.pumpWidget(_row(state: 'snoozed', onSnooze: (_) async => true));
    expect(find.byType(ReevInteractionSnoozeTap), findsNothing);

    // A userInput that is not an Ask draws as a permission and cannot snooze
    // either (TaskInteractionBadge.tsx:41-43).
    await tester.pumpWidget(_row(toolName: 'ExitPlanMode', state: null, onSnooze: (_) async => true));
    expect(find.byType(ReevInteractionSnoozeTap), findsNothing);
  });

  testWidgets('the tap changes neither the row nor where the mark is drawn',
      (tester) async {
    await tester.pumpWidget(_row(onSnooze: null));
    final plainRow = tester.getSize(find.byType(ReevSidebarTaskRow));
    final plainMark = tester.getCenter(find.byType(ReevTaskInteractionGlyph));
    await tester.pumpWidget(_row(onSnooze: (_) async => true));
    final tappableRow = tester.getSize(find.byType(ReevSidebarTaskRow));
    final tappableMark = tester.getCenter(find.byType(ReevTaskInteractionGlyph));
    expect(tappableRow, plainRow);
    expect(tappableMark, plainMark,
        reason: 'the 44dp target comes from the padding the row gives up, not from the row growing');
  });

  testWidgets('the row offers the stop action to a screen reader', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(_row(onSnooze: (_) async => true));
    final node = tester.getSemantics(find.byType(ReevSidebarTaskRow));
    final ids = node.getSemanticsData().customSemanticsActionIds ?? const <int>{};
    final labels = [
      for (final id in ids) ?CustomSemanticsAction.getAction(id)?.label,
    ];
    expect(labels, contains('Stop timer'));
    handle.dispose();
  });
}
