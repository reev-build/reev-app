import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// Port of the reference's own cases for `getTaskInteractionBadgePresentation`
/// (TaskInteractionBadge.test.ts:24-103): the first minute is static and still
/// snoozable, the ring then counts the absolute four minutes, a snoozed prompt
/// and a permission are both static, and a userInput that is not an Ask draws
/// as a permission.
void main() {
  ReevInteractionBadgePresentation? present(int nowMs,
          {ReevInteractionKind? kind = ReevInteractionKind.userInput,
          String? toolName = 'AskUserQuestion',
          bool hasAutoResolution = true,
          String? state = 'visibleCountdown',
          int? visibleAtMs = 60000,
          int? deadlineAtMs = 300000,
          bool legacyPending = false}) =>
      reevInteractionBadgePresentation(
        kind: kind,
        legacyPending: legacyPending,
        toolName: toolName,
        hasAutoResolution: hasAutoResolution,
        autoResolutionState: state,
        visibleAtMs: visibleAtMs,
        deadlineAtMs: deadlineAtMs,
        nowMs: nowMs,
      );

  test('keeps the first minute static, then derives absolute four-minute progress',
      () {
    for (final at in [0, 59000]) {
      final p = present(at)!;
      expect(p.kind, ReevInteractionKind.userInput);
      expect(p.countdownProgress, isNull);
      expect(p.canSnooze, isTrue, reason: 'the hidden grace still snoozes: at $at');
    }
    expect(present(60000)!.countdownProgress, 1);
    expect(present(180000)!.countdownProgress, 0.5);
    expect(present(300000)!.countdownProgress, 0);
    expect(present(180000)!.canSnooze, isTrue);
  });

  test('a snoozed prompt and a permission are both static and cannot snooze', () {
    final snoozed = present(300000, state: 'snoozed')!;
    expect(snoozed.kind, ReevInteractionKind.userInput);
    expect(snoozed.canSnooze, isFalse);
    expect(snoozed.countdownProgress, isNull);

    final permission = present(300000, kind: ReevInteractionKind.permission)!;
    expect(permission.kind, ReevInteractionKind.permission);
    expect(permission.canSnooze, isFalse);

    final exitPlan = present(300000,
        toolName: 'ExitPlanMode', hasAutoResolution: false, state: null,
        visibleAtMs: null, deadlineAtMs: null)!;
    expect(exitPlan.kind, ReevInteractionKind.permission,
        reason: 'a userInput that is not an Ask draws as a permission');
    expect(exitPlan.canSnooze, isFalse);
  });

  test('a known Ask snoozes before its autoResolution frame arrives', () {
    final known = present(0, hasAutoResolution: false, state: null,
        visibleAtMs: null, deadlineAtMs: null)!;
    expect(known.kind, ReevInteractionKind.userInput);
    expect(known.canSnooze, isTrue);
    expect(known.countdownProgress, isNull);

    // The old summary's fallback: no toolName, but the clock is there.
    final old = present(0, toolName: null, state: 'hiddenGrace')!;
    expect(old.kind, ReevInteractionKind.userInput);
    expect(old.canSnooze, isTrue);
  });

  test('no interaction draws nothing, and a legacy pending is a permission', () {
    expect(present(0, kind: null, hasAutoResolution: false), isNull);
    final legacy = present(0, kind: null, hasAutoResolution: false, legacyPending: true)!;
    expect(legacy.kind, ReevInteractionKind.permission);
    expect(legacy.canSnooze, isFalse);
  });
}
