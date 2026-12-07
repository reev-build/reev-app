// Port of run-status-presentation.ts (STATUS_DOT) plus the lamp rule of
// WorkflowTimelineLedge.tsx's stationLampClass: every shape and colour of a
// status lamp. Consumers bring their own size and roundness; this is only
// the shape difference (pulse / solid dot / halo ring / empty ring) and the
// colour ROLE. The timeline's station lamps, the sidebar lists, the run
// directory and the task list share it: one feature, one way to draw
// "running". Colours resolve through reev_design tokens at paint time.
//
// running uses warning (the activity colour), not primary: primary flips
// near-black under light themes and reads as "emphasis", not "in motion";
// the activity colour is reserved for things actually moving (lamps, the
// marching light, spinners).
import 'timeline_holes.dart';
import 'workflow_graph.dart';

enum LampShape {
  /// Solid dot.
  solid,

  /// Solid dot with a 30% halo ring (failed).
  halo,

  /// 1.5px empty ring, transparent fill (pending; nothing has run).
  ring,

  /// 1.5px DASHED empty ring (an open / waiting hole: not code yet).
  dashedRing,
}

enum LampColorRole { success, destructive, warning, foregroundSubtlest }

class LampSpec {
  const LampSpec({
    required this.shape,
    required this.colorRole,
    this.pulsing = false,
    this.steadyGlow = false,
  });
  final LampShape shape;
  final LampColorRole colorRole;

  /// Breathing pulse (running). The only glowing thing on the canvas.
  final bool pulsing;

  /// A constant 3px glow, NOT pulsing (a waiting hole: nothing runs there).
  final bool steadyGlow;
}

/// STATUS_DOT: the lamp of a step status.
LampSpec statusDot(StepRunStatus status) => switch (status) {
      StepRunStatus.done => const LampSpec(
          shape: LampShape.solid, colorRole: LampColorRole.success),
      StepRunStatus.failed => const LampSpec(
          shape: LampShape.halo, colorRole: LampColorRole.destructive),
      StepRunStatus.pending => const LampSpec(
          shape: LampShape.ring, colorRole: LampColorRole.foregroundSubtlest),
      StepRunStatus.running => const LampSpec(
          shape: LampShape.solid,
          colorRole: LampColorRole.warning,
          pulsing: true),
    };

/// stationLampClass: a station's lamp. An open / waiting hole is a 1.5px
/// dashed unfilled lamp; waiting switches the stroke to warning and adds the
/// steady 3px glow. Once filled it is an ordinary lamp. All three places
/// that draw a lamp (rail row, band lamp layer, ledge) go through here, so a
/// hole looks the same everywhere.
LampSpec stationLamp(StepRunStatus? status, TimelineHole? hole) {
  if (hole != null && hole.state != TimelineHoleState.filled) {
    return LampSpec(
      shape: LampShape.dashedRing,
      colorRole: hole.state == TimelineHoleState.waiting
          ? LampColorRole.warning
          : LampColorRole.foregroundSubtlest,
      steadyGlow: hole.state == TimelineHoleState.waiting,
    );
  }
  return statusDot(status ?? StepRunStatus.pending);
}

/// RUN_STATUS_DOT: the run's overall status (five values) derived from the
/// four-value lamp vocabulary. stopped goes neutral, not destructive:
/// stopping (user cancel, process death, model-side error) is recoverable,
/// not a script failure; only errored is destructive.
LampSpec runStatusDot(RunStatus status) => switch (status) {
      RunStatus.pending => statusDot(StepRunStatus.pending),
      RunStatus.running => statusDot(StepRunStatus.running),
      RunStatus.completed => statusDot(StepRunStatus.done),
      RunStatus.errored => statusDot(StepRunStatus.failed),
      RunStatus.stopped => statusDot(StepRunStatus.pending),
    };

/// RUN_STATUS_TEXT: the semantic colour of a status WORD (a status always
/// has a word, never colour alone). Same judgement as the dot, text channel.
LampColorRole runStatusTextRole(RunStatus status) => switch (status) {
      RunStatus.pending => LampColorRole.foregroundSubtlest,
      RunStatus.running => LampColorRole.warning,
      RunStatus.completed => LampColorRole.success,
      RunStatus.errored => LampColorRole.destructive,
      RunStatus.stopped => LampColorRole.foregroundSubtlest,
    };

/// DRAFT_FEEDBACK_DOT: the empty-ring lamp of a compile-feedback row. Same
/// shape as a not-yet-started station; the colour only says whether
/// attention is still pending: `open` is the lineage's newest draft (the
/// loop lives, or the model stopped there), `settled` has a newer draft
/// after it. Never destructive: red belongs to errored runs only.
LampSpec draftFeedbackDot({required bool open}) => open
    ? const LampSpec(shape: LampShape.ring, colorRole: LampColorRole.warning)
    : statusDot(StepRunStatus.pending);
