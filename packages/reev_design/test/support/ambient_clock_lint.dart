// The guard for the defect class behind 368e20c1: a golden that renders a
// widget which reads the wall clock records the minute it was cut and reds at
// every other minute. The widget looks deterministic, because every value the
// test passes is fixed. What is not fixed is the clock the widget falls back
// to.
//
// So the check is not "is a time-bearing parameter missing". A row that
// deliberately carries no time draws no time, and several fixtures now do
// exactly that. The check is "was the widget given time-bearing state but no
// clock", which is the only combination that makes it read DateTime.now().
//
// Private widgets cannot be reached by type from a test, so they are covered
// by an [AmbientClockAllowance] entry: a widget name and a reason. An entry
// whose reason is empty is itself a failure, so the list cannot rot into a
// blanket exemption.
//
// Usage, in a test that cuts a master:
//
//   await shot(t, ...);
//   expectNoAmbientClockReads(t);
//
// The self-test next to this file proves the guard throws on a widget that
// would read the wall clock, so a guard that quietly passes everything fails
// its own test rather than shipping.

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// One deliberate exemption: the widget, and why its unset clock is correct.
class AmbientClockAllowance {
  const AmbientClockAllowance(this.widget, this.reason);

  /// Widget class name as it appears in the tree, for the failure message.
  final String widget;

  /// Why this site may read the wall clock. Never empty.
  final String reason;
}

/// Fails when a rendered widget was given time-bearing state and no clock, so
/// it reads the wall clock and a master cut from it records the cut minute.
///
/// Names the parameter in the failure, because the fix is always to pass the
/// clock, not to change the label.
void expectNoAmbientClockReads(
  WidgetTester tester, {
  List<AmbientClockAllowance> allow = const [],
}) {
  final problems = <String>[];

  for (final allowance in allow) {
    if (allowance.reason.trim().isEmpty) {
      problems.add(
        'the allowlist entry for ${allowance.widget} carries no reason. An '
        'exemption without a reason is a blanket exemption nobody can audit; '
        'write down why this widget may read the wall clock.',
      );
    }
  }

  bool allowed(String widget) =>
      allow.any((a) => a.widget == widget && a.reason.trim().isNotEmpty);

  for (final element in tester.allElements) {
    final widget = element.widget;

    if (widget is ReevWorkingIndicator) {
      // since: null and durationMs: null draws the label with no duration at
      // all, which reads no clock. Anything else computes elapsed from "now".
      final drawsDuration = widget.since != null || widget.durationMs != null;
      if (drawsDuration && widget.clock == null) {
        problems.add(
          'ReevWorkingIndicator was given '
          '${widget.since != null ? 'since: ${widget.since}' : 'durationMs: ${widget.durationMs}'}'
          ' but no clock, so its duration reads DateTime.now() and the master '
          'records the minute it was cut. Pass clock: () => <fixed time>, or '
          'leave since and durationMs null if the shot should show no '
          'duration.',
        );
      }
    }

    if (widget is ReevTaskInteractionGlyph) {
      final drawsCountdown =
          widget.visibleAtMs != null || widget.deadlineAtMs != null;
      if (drawsCountdown && widget.clock == null) {
        problems.add(
          'ReevTaskInteractionGlyph was given '
          '${widget.visibleAtMs != null ? 'visibleAtMs: ${widget.visibleAtMs}' : 'deadlineAtMs: ${widget.deadlineAtMs}'}'
          ' but no clock, so its countdown ring reads DateTime.now() and the '
          'master records the second it was cut. Pass clock: () => <fixed '
          'time>, or leave both null if the shot should show no countdown.',
        );
      }
    }
  }

  if (problems.isEmpty) return;

  fail(
    'ambient clock read in a rendered tree:\n'
    '${problems.map((p) => '  - $p').join('\n')}',
  );
}
