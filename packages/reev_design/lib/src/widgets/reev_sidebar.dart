import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import '../tokens/reev_bidi.dart';
import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_spacing.dart';
import 'reev_focus.dart';
import 'reev_layout_widgets.dart';
import 'reev_motion_widgets.dart';
import '../tokens/reev_legible.dart';

/// Section heading in the sidebar task list (original: `h3` px-2.5 py-1,
/// medium weight, subtlest color; uppercase + tracking on mobile).
class ReevSidebarHeading extends StatelessWidget {
  const ReevSidebarHeading(this.label, {super.key, this.upper = true});
  final String label;

  /// Mobile drawer style: small, semibold, uppercase.
  final bool upper;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      header: true,
      child: Padding(
        padding: const EdgeInsetsDirectional.fromSTEB(10, 8, 10, 4),
        child: Text(
          upper ? label.toUpperCase() : label,
          style: (upper ? t.xs : t.sm).copyWith(
            color: reevLegibleText(
              c.foregroundSubtlest,
              c.sidebar,
              c.foreground,
            ),
            fontWeight: upper ? FontWeight.w600 : FontWeight.w500,
            letterSpacing: upper && !hasCursiveLetters(label) ? 0.6 : 0,
          ),
        ),
      ),
    );
  }
}

/// The badge's tap, as a touch target rather than a 16px glyph.
///
/// The reference's affordance is discovered by hover (TaskInteractionBadge.tsx:
/// 147-158 swaps the tag for the stop label under `group-hover`), and a phone
/// has no hover, so the target has to be findable by size and by press instead:
/// a [size] square (44 by default, the smallest a thumb hits reliably) around
/// the glyph, a tooltip carrying the same words the reference shows on hover,
/// and the ink splash every other control in this sidebar answers a press with.
///
/// A second press on the same prompt is dropped until the first settles, and a
/// refusal or a throw re-arms it - the reference's guard
/// (TaskInteractionBadge.tsx:117-136), which is what keeps a double tap from
/// sending two commands. The target is only built when the prompt can be
/// snoozed, so the tap never exists on a permission.
class ReevInteractionSnoozeTap extends StatefulWidget {
  const ReevInteractionSnoozeTap({
    super.key,
    required this.interactionId,
    required this.label,
    required this.onSnooze,
    this.child,
    this.size = 44,
  });

  /// The prompt this tap stops; the guard is keyed by it.
  final String interactionId;

  /// The catalog's words for the action (reference `taskList.stopCountdown`).
  final String label;

  /// True when the engine paused the countdown. False, or a throw, re-arms the
  /// tap so the row does not keep a stop that never happened.
  final Future<bool> Function(String interactionId) onSnooze;

  /// What sits inside the target. The row draws its glyph itself and passes
  /// nothing, so the mark is not drawn twice.
  final Widget? child;

  final double size;

  @override
  State<ReevInteractionSnoozeTap> createState() =>
      _ReevInteractionSnoozeTapState();
}

class _ReevInteractionSnoozeTapState extends State<ReevInteractionSnoozeTap> {
  /// Set while a request for this prompt is in flight, and left set once it
  /// succeeded: an already-snoozed prompt is not snoozed again.
  bool _requested = false;

  @override
  void didUpdateWidget(covariant ReevInteractionSnoozeTap old) {
    super.didUpdateWidget(old);
    // A new prompt is a new guard. The next question arrives on the same row, so
    // the State that carried the previous accepted press is reused: without this
    // reset the tap stays latched and the new prompt cannot be stopped at all,
    // silently, with not even a refusal to show for it. Comparing the id is what
    // keeps the latch for the id it belongs to - a rebuild that is not a new
    // question must not clear it, or one double tap fires twice.
    if (old.interactionId != widget.interactionId) _requested = false;
  }

  Future<void> _tap() async {
    if (_requested) return;
    setState(() => _requested = true);
    var accepted = false;
    try {
      accepted = await widget.onSnooze(widget.interactionId);
    } catch (_) {
      accepted = false;
    }
    if (!accepted && mounted) setState(() => _requested = false);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
      button: true,
      label: widget.label,
      onTap: _tap,
      excludeSemantics: true,
      child: ReevTooltip(
        message: widget.label,
        child: InkWell(
          onTap: _tap,
          customBorder: const CircleBorder(),
          hoverColor: c.menuHover,
          borderRadius: BorderRadius.circular(widget.size / 2),
          child: SizedBox(
            width: widget.size,
            height: widget.size,
            child: Center(child: widget.child ?? const SizedBox.shrink()),
          ),
        ),
      ),
    );
  }
}

/// Flat sidebar task row: transparent, 8dp radius, status dot, one-line
/// title, optional pin and trailing time, unread dot. Selected = menuHover fill
/// plus a short brand rail at the start edge (no border, no pill: the original
/// sidebar stays flat). With [projectName] a muted folder + project line sits
/// under the title. 44 hit height.
class ReevSidebarTaskRow extends StatelessWidget {
  const ReevSidebarTaskRow({
    super.key,
    required this.title,
    this.time,
    this.status,
    this.pinned = false,
    this.unread = false,
    this.waiting = false,
    this.waitingLabel,
    this.interactionKind = ReevInteractionKind.permission,
    this.interactionId,
    this.interactionToolName,
    this.hasAutoResolution = false,
    this.autoResolutionState,
    this.countdownVisibleAtMs,
    this.countdownDeadlineAtMs,
    this.snoozeLabel,
    this.onSnoozeCountdown,
    this.selected = false,
    this.onTap,
    this.onLongPress,
    this.semanticLabel,
    this.projectName,
    this.dragHandle,
  });
  final String title;
  final String? time;

  /// Trailing reorder affordance. Null on a row that cannot be dragged, which
  /// is every row until the sidebar is showing a manual order.
  final Widget? dragHandle;

  /// Project the task belongs to. Leave null inside a project section (the
  /// header already says it).
  final String? projectName;

  /// Leading status color (running, error, idle...). Null shows no dot.
  final Color? status;
  final bool pinned;
  final bool unread;

  /// The session is blocked on the user's Allow/Deny answer (the engine's
  /// `waiting_permission`). The leading slot then carries
  /// [ReevTaskAttentionGlyph] instead of a status dot: it is the one state the
  /// user has to act on, so it outranks unread and the status color.
  final bool waiting;

  /// The catalog's words for [waiting], appended to the row's semantics label.
  /// The design package carries no strings, so the app passes its own.
  final String? waitingLabel;

  /// Which prompt this row is blocked on, and its auto-resolution window when
  /// the prompt will answer itself (reference TaskInteractionBadge.tsx:48-58).
  final ReevInteractionKind interactionKind;
  final int? countdownVisibleAtMs, countdownDeadlineAtMs;

  /// The prompt's own facts, which decide whether the tap exists at all: its id
  /// (what the command sends), its toolName and autoResolution (only an
  /// AskUserQuestion counts down) and the state that says it is already snoozed.
  final String? interactionId, interactionToolName, autoResolutionState;
  final bool hasAutoResolution;

  /// The catalog's words for the tap; the design package carries no strings, so
  /// the app passes its own (same pattern as [waitingLabel]).
  final String? snoozeLabel;

  /// Stops this prompt's countdown. Null on a row with no transport, which is
  /// also what makes the glyph a plain mark again (reference
  /// TaskInteractionBadge.tsx:114).
  final Future<bool> Function(String interactionId)? onSnoozeCountdown;

  final bool selected;
  final VoidCallback? onTap;

  /// Optional long press (e.g. open the row's context menu).
  final VoidCallback? onLongPress;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    // Leading indicator precedence (reference grouped/task-row.tsx:405-411 @82a618d4):
    // error, then unread, then loading. The app passes destructive for an
    // error and brand for a running turn, so the color tells them apart.
    final unreadDotColor = c.iconBlue;
    final Color? leading = status == c.destructive
        ? status
        : (unread ? unreadDotColor : status);
    final t = context.typography;
    final r = context.shape.lgRadius;
    final baseLabel = projectName == null
        ? stripBidiControls(title)
        : '${stripBidiControls(title)}, ${stripBidiControls(projectName!)}';
    final label = semanticLabel ??
        (waiting && waitingLabel != null
            ? '$baseLabel, ${stripBidiControls(waitingLabel!)}'
            : baseLabel);
    // The reference's canSnooze, and the two reasons it can still be false on a
    // row that has a prompt: the badge has no handler, or the prompt is a
    // permission / already snoozed. canSnooze does not depend on the clock -
    // only the ring does - so nowMs is not read here.
    final canSnooze = waiting &&
        interactionId != null &&
        snoozeLabel != null &&
        onSnoozeCountdown != null &&
        (reevInteractionBadgePresentation(
              kind: interactionKind,
              toolName: interactionToolName,
              hasAutoResolution: hasAutoResolution,
              autoResolutionState: autoResolutionState,
              visibleAtMs: countdownVisibleAtMs,
              deadlineAtMs: countdownDeadlineAtMs,
              nowMs: 0,
            )?.canSnooze ??
            false);
    return Semantics(
      button: true,
      selected: selected,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      // The row is one merged node, so the tap inside it is not a node of its
      // own: a screen reader reaches the same action through the rotor. This
      // path is not debounced the way the pointer path is, and does not need to
      // be - a rotor activation is one deliberate action, and the engine refuses
      // a second snooze of the same prompt.
      customSemanticsActions: canSnooze
          ? {CustomSemanticsAction(label: snoozeLabel!): () => onSnoozeCountdown!(interactionId!)}
          : null,
      onLongPress: onLongPress,
      child: ReevFocusRing(
        borderRadius: r,
        child: Material(
          type: MaterialType.transparency,
          child: InkWell(
            onTap: onTap,
            onLongPress: onLongPress,
            borderRadius: r,
            hoverColor: c.menuHover,
            child: Container(
              constraints: const BoxConstraints(
                minHeight: ReevSpacing.minTouchTarget,
              ),
              // With a tap target the row's height comes from the target, not
              // from the padding, so the drawn row keeps its 44 either way
              // (34 + 2*5, or 44 + 0).
              padding: EdgeInsetsDirectional.symmetric(
                horizontal: 10,
                vertical: canSnooze ? 0 : 5,
              ),
              decoration: BoxDecoration(
                borderRadius: r,
                color: selected ? c.menuHover : null,
              ),
              child: Stack(
                clipBehavior: Clip.none,
                alignment: AlignmentDirectional.centerStart,
                children: [
                  if (selected)
                    PositionedDirectional(
                      start: -8,
                      child: Container(
                        width: 3,
                        height: 16,
                        decoration: BoxDecoration(
                          color: c.brand,
                          borderRadius: BorderRadius.circular(2),
                        ),
                      ),
                    ),
                  Row(
                    children: [
                      // Reference grouped/task-row.tsx:405-411 @82a618d4: the leading
                      // 16px slot carries one 6px dot, error over unread over
                      // loading. The app passes destructive for an error and
                      // brand for a running turn, so the color identifies the
                      // error case here.
                      SizedBox(
                        width: 16,
                        child: waiting
                            ? Center(
                                child: ReevTaskInteractionGlyph(
                                  kind: interactionKind,
                                  toolName: interactionToolName,
                                  hasAutoResolution: hasAutoResolution,
                                  autoResolutionState: autoResolutionState,
                                  visibleAtMs: countdownVisibleAtMs,
                                  deadlineAtMs: countdownDeadlineAtMs,
                                ),
                              )
                            : leading == null
                                ? null
                                : Center(
                                    child: Container(
                                      key: leading == unreadDotColor
                                          ? const ValueKey('sb.task.unread')
                                          : null,
                                      width: 6,
                                      height: 6,
                                      decoration: BoxDecoration(
                                        color: leading,
                                        shape: BoxShape.circle,
                                      ),
                                    ),
                                  ),
                      ),
                      const SizedBox(width: ReevSpacing.s2),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            BidiText(
                              title,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.base.copyWith(
                                color: c.foreground,
                                fontWeight: selected
                                    ? FontWeight.w600
                                    : FontWeight.w400,
                              ),
                            ),
                            if (projectName != null)
                              Padding(
                                padding: const EdgeInsetsDirectional.only(
                                  top: 1,
                                ),
                                child: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Icon(
                                      Icons.folder_outlined,
                                      size: 12,
                                      color: c.foregroundSubtlest,
                                    ),
                                    const SizedBox(width: 4),
                                    Flexible(
                                      child: BidiText(
                                        projectName!,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: t.xs.copyWith(
                                          color: reevLegibleText(
                                            c.foregroundSubtlest,
                                            c.sidebar,
                                            c.foreground,
                                          ),
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                          ],
                        ),
                      ),
                      if (pinned) ...[
                        const SizedBox(width: ReevSpacing.s1),
                        Icon(
                          Icons.push_pin_outlined,
                          size: 14,
                          color: c.foregroundSubtle,
                        ),
                      ],
                      if (time != null) ...[
                        const SizedBox(width: ReevSpacing.s2),
                        Text(
                          time!,
                          style: t.xs.copyWith(
                            color: reevLegibleText(
                              c.foregroundSubtlest,
                              c.sidebar,
                              c.foreground,
                            ),
                          ),
                        ),
                      ],
                      if (dragHandle != null) ...[
                        const SizedBox(width: ReevSpacing.s1),
                        dragHandle!,
                      ],
                    ],
                  ),
                  // The tap sits over the leading slot rather than inside it: a
                  // 16px box cannot hold a 44px target, and the row's own width
                  // and height stay exactly what they were.
                  if (canSnooze)
                    PositionedDirectional(
                      start: 0,
                      top: 0,
                      bottom: 0,
                      width: 44,
                      child: ReevInteractionSnoozeTap(
                        interactionId: interactionId!,
                        label: snoozeLabel!,
                        onSnooze: onSnoozeCountdown!,
                      ),
                    ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Which prompt a session is blocked on (reference TaskInteractionBadge.tsx:16
/// at 82a618d4: `kind: "permission" | "userInput"`). Permission is a tool
/// Allow/Deny; userInput is a question the model asked and cannot continue
/// without.
enum ReevInteractionKind { permission, userInput }

/// Countdown progress for an auto-resolving prompt, 0..1, or null when there is
/// nothing to draw yet. Port of the reference's presentation
/// (TaskInteractionBadge.tsx:58-69): before `visibleAt` the badge shows no fill,
/// after it `progress = (deadlineAt - now) / max(1, deadlineAt - visibleAt)`,
/// clamped to 0..1.
double? reevInteractionCountdownProgress(
    int? visibleAtMs, int? deadlineAtMs, int nowMs) {
  if (visibleAtMs == null || deadlineAtMs == null) return null;
  if (nowMs < visibleAtMs) return null;
  final duration = deadlineAtMs - visibleAtMs;
  final progress = (deadlineAtMs - nowMs) / (duration < 1 ? 1 : duration);
  return progress < 0 ? 0 : (progress > 1 ? 1 : progress);
}

/// What the badge draws and whether its tap does anything, or null when the
/// row has no prompt to show.
class ReevInteractionBadgePresentation {
  const ReevInteractionBadgePresentation(
      {required this.kind, this.countdownProgress, required this.canSnooze});
  final ReevInteractionKind kind;

  /// Ring fill, 0..1. Null during the hidden grace, which draws no fill.
  final double? countdownProgress;

  /// The tap stops the countdown. False for a permission, and false once the
  /// prompt is already snoozed.
  final bool canSnooze;
}

/// Port of the reference's `getTaskInteractionBadgePresentation`
/// (TaskInteractionBadge.tsx:33-59). [kind] null means the row carries no
/// pending interaction; [legacyPending] is the older summary that only knew a
/// session was waiting.
///
/// Three things the reference is specific about, each of which a plausible
/// "only with an open countdown" reading gets wrong:
/// - A `userInput` is an Ask only when its toolName says so or it carries an
///   autoResolution; an ExitPlanMode prompt is a userInput that draws as a
///   permission and cannot snooze (:41-43, :72-76 in its own test).
/// - A known Ask with no autoResolution yet still snoozes: the prompt and the
///   durable autoResolution event arrive a frame apart (:45-49).
/// - The hidden grace snoozes too. The tap is about stopping the timer, not
///   about the ring being drawn yet (:53-55).
ReevInteractionBadgePresentation? reevInteractionBadgePresentation({
  required ReevInteractionKind? kind,
  bool legacyPending = false,
  String? toolName,
  bool hasAutoResolution = false,
  String? autoResolutionState,
  int? visibleAtMs,
  int? deadlineAtMs,
  required int nowMs,
}) {
  if (kind == null) {
    return legacyPending
        ? const ReevInteractionBadgePresentation(
            kind: ReevInteractionKind.permission, canSnooze: false)
        : null;
  }
  final isAsk = kind == ReevInteractionKind.userInput &&
      ((toolName ?? '').trim().toLowerCase() == 'askuserquestion' ||
          hasAutoResolution);
  if (!isAsk) {
    return const ReevInteractionBadgePresentation(
        kind: ReevInteractionKind.permission, canSnooze: false);
  }
  if (!hasAutoResolution) {
    return const ReevInteractionBadgePresentation(
        kind: ReevInteractionKind.userInput, canSnooze: true);
  }
  if (autoResolutionState == 'snoozed') {
    return const ReevInteractionBadgePresentation(
        kind: ReevInteractionKind.userInput, canSnooze: false);
  }
  if (visibleAtMs != null && nowMs < visibleAtMs) {
    return const ReevInteractionBadgePresentation(
        kind: ReevInteractionKind.userInput, canSnooze: true);
  }
  return ReevInteractionBadgePresentation(
      kind: ReevInteractionKind.userInput,
      countdownProgress:
          reevInteractionCountdownProgress(visibleAtMs, deadlineAtMs, nowMs),
      canSnooze: true);
}

/// The sidebar's attention glyph: this session is blocked on the user. Amber,
/// and deliberately none of the other slot states: not the running spinner, not
/// the blue unread dot, not the destructive error dot.
///
/// Two marks, because the reference tells them apart: a warning triangle for a
/// tool Allow/Deny, a question mark for a model question. When the prompt
/// auto-resolves, the same slot draws the remaining time as a ring around the
/// mark (reference TaskInteractionBadge.tsx:144 countdown fill), ticking once a
/// second while the window is open. It is drawn only while the hub reports the
/// interaction, so answering it removes the glyph on the next frame: no latch.
class ReevTaskInteractionGlyph extends StatefulWidget {
  const ReevTaskInteractionGlyph({
    super.key,
    this.kind = ReevInteractionKind.permission,
    this.toolName,
    this.hasAutoResolution = false,
    this.autoResolutionState,
    this.visibleAtMs,
    this.deadlineAtMs,
    this.clock,
  });

  final ReevInteractionKind kind;

  /// The prompt's tool name and autoResolution, as the hub reports them: an
  /// AskUserQuestion is the only prompt that counts down and can be stopped, and
  /// [autoResolutionState] is how a snoozed one reports itself
  /// (reevInteractionBadgePresentation).
  final String? toolName;
  final bool hasAutoResolution;
  final String? autoResolutionState;

  /// Auto-resolution window, epoch millis. Both null = no countdown.
  final int? visibleAtMs, deadlineAtMs;

  /// Injected clock for tests; production reads the wall clock.
  final DateTime Function()? clock;

  @override
  State<ReevTaskInteractionGlyph> createState() =>
      _ReevTaskInteractionGlyphState();
}

class _ReevTaskInteractionGlyphState extends State<ReevTaskInteractionGlyph> {
  Timer? _ticker;
  late int _nowMs = _read();

  int _read() =>
      (widget.clock?.call() ?? DateTime.now()).millisecondsSinceEpoch;

  @override
  void initState() {
    super.initState();
    _startTicker();
  }

  @override
  void didUpdateWidget(ReevTaskInteractionGlyph old) {
    super.didUpdateWidget(old);
    if (old.visibleAtMs != widget.visibleAtMs ||
        old.deadlineAtMs != widget.deadlineAtMs) {
      _ticker?.cancel();
      _nowMs = _read();
      _startTicker();
    }
  }

  void _startTicker() {
    if (widget.visibleAtMs == null || widget.deadlineAtMs == null) return;
    if (widget.autoResolutionState == 'snoozed') return;
    _ticker = Timer.periodic(const Duration(seconds: 1), (_) {
      if (!mounted) return;
      setState(() => _nowMs = _read());
    });
  }

  @override
  void dispose() {
    _ticker?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    // One source for both the ring and the mark: a userInput that is not an Ask
    // (ExitPlanMode) draws as a permission and never counts down, and a snoozed
    // prompt keeps its mark with no ring (reference TaskInteractionBadge.tsx:41-58).
    final presentation = reevInteractionBadgePresentation(
      kind: widget.kind,
      toolName: widget.toolName,
      hasAutoResolution: widget.hasAutoResolution,
      autoResolutionState: widget.autoResolutionState,
      visibleAtMs: widget.visibleAtMs,
      deadlineAtMs: widget.deadlineAtMs,
      nowMs: _nowMs,
    );
    final progress = presentation?.countdownProgress;
    // The mark stays keyed on the hub's kind, which is this port's recorded
    // simplification: the reference decides Ask identity from toolName and
    // autoResolution (TaskInteractionBadge.tsx:21-43) and draws an ExitPlanMode
    // userInput as a permission. Ours draws the question mark for every
    // userInput; what the presentation changes here is the ring, and the tap,
    // which is absent for a non-Ask either way.
    final isQuestion = widget.kind == ReevInteractionKind.userInput;
    return SizedBox(
      width: 16,
      height: 16,
      child: Stack(
        alignment: Alignment.center,
        children: [
          if (progress != null)
            SizedBox(
              width: 16,
              height: 16,
              child: CircularProgressIndicator(
                key: const ValueKey('sb.task.countdown'),
                value: progress,
                strokeWidth: 1.5,
                color: c.warning,
                backgroundColor: c.warning.withValues(alpha: 0.25),
              ),
            ),
          Icon(
            isQuestion ? Icons.help_outline : Icons.warning_amber_rounded,
            key: ValueKey(
                isQuestion ? 'sb.task.needsInput' : 'sb.task.needsYou'),
            size: progress != null ? 10 : 14,
            color: c.warning,
          ),
        ],
      ),
    );
  }
}

/// Project header in the grouped list (original project row: 36 high on
/// desktop, 44 on touch, rounded-xl, folder glyph, subtle name, unread dot,
/// task count, "new chat" and "more" actions that stay visible on touch).
class ReevSidebarProjectHeader extends StatelessWidget {
  const ReevSidebarProjectHeader({
    super.key,
    required this.name,
    required this.count,
    required this.expanded,
    required this.onToggle,
    this.unread = false,
    this.pinned = false,
    this.hostTag,
    this.onNewChat,
    this.newChatLabel = '',
    this.onMore,
    this.moreLabel = '',
  });
  final String name;
  final int count;
  final bool expanded;
  final VoidCallback onToggle;
  final bool unread;
  final bool pinned;

  /// Remote host tag (original `max-w-24 truncate` muted tag).
  final String? hostTag;
  final VoidCallback? onNewChat;
  final String newChatLabel;
  final VoidCallback? onMore;
  final String moreLabel;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final r = context.shape.xlRadius;
    Widget action(IconData icon, String label, VoidCallback? onTap) =>
        Semantics(
          button: true,
          label: label,
          onTap: onTap,
          excludeSemantics: true,

          child: ReevFocusRing(
            borderRadius: r,
            child: InkWell(
              onTap: onTap,
              borderRadius: r,
              child: SizedBox(
                width: ReevSpacing.minTouchTarget,
                height: ReevSpacing.minTouchTarget,
                child: Icon(icon, size: 16, color: c.foregroundSubtle),
              ),
            ),
          ),
        );
    return Row(
      children: [
        Expanded(
          child: Semantics(
            button: true,
            expanded: expanded,
            label: '${stripBidiControls(name)}, $count',
            onTap: onToggle,
            excludeSemantics: true,

            child: ReevFocusRing(
              borderRadius: r,
              child: InkWell(
                onTap: onToggle,
                borderRadius: r,
                hoverColor: c.surfaceHover,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(
                    minHeight: ReevSpacing.minTouchTarget,
                  ),
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 10,
                    ),
                    child: LayoutBuilder(builder: (ctx, cons) {
                      // 35% of the header, capped at 96.
                      final tagCap = math.min(96.0, cons.maxWidth * 0.35);
                      return Row(
                        children: [
                          Icon(
                            expanded
                                ? Icons.folder_open_outlined
                                : Icons.folder_outlined,
                            size: 16,
                            color: c.foregroundSubtle,
                          ),
                          const SizedBox(width: ReevSpacing.s2),
                          // The name is the identifier; the tag is secondary.
                          // Sharing the header 3:1 (name:tag) instead of
                          // flexible-name-plus-a-flat-96dp-tag keeps the name
                          // whole at default text size and lets the tag
                          // ellipsize first as text grows. The before/after
                          // fractions are asserted in
                          // test/sidebar_header_share_test.dart.
                          Expanded(
                            flex: 3,
                            child: BidiText(
                              name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.base.copyWith(
                                color: c.foreground,
                                fontWeight: FontWeight.w500,
                              ),
                            ),
                          ),
                          if (hostTag != null) ...[
                            const SizedBox(width: ReevSpacing.s2),
                            // A flat 96 dp cap reserves 96 dp even when the
                            // tag only wants 76, and the name pays for it.
                            // min(96, 35% of the header) makes the cap a share
                            // instead, so the tag gives way first and the name
                            // keeps its room.
                            Flexible(
                              flex: 1,
                              child: ConstrainedBox(
                                constraints: BoxConstraints(maxWidth: tagCap),
                                child: Text(
                                  hostTag!,
                                  // The tag keeps the direction of its own
                                  // words, so a Latin host name ellipsizes at
                                  // its end ("work-m...") inside an RTL header
                                  // instead of at its start ("...work-m").
                                  textDirection: firstStrongDirection(hostTag!),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: t.xs.copyWith(
                                    color: reevLegibleText(
                                      c.foregroundSubtlest,
                                      c.sidebar,
                                      c.foreground,
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          ],
                          if (pinned) ...[
                            const SizedBox(width: ReevSpacing.s1),
                            Icon(
                              Icons.push_pin_outlined,
                              size: 12,
                              color: c.foregroundSubtle,
                            ),
                          ],
                          if (unread) ...[
                            const SizedBox(width: ReevSpacing.s2),
                            Container(
                              width: 6,
                              height: 6,
                              decoration: BoxDecoration(
                                color: c.iconBlue,
                                shape: BoxShape.circle,
                              ),
                            ),
                          ],
                          Container(
                            padding: const EdgeInsetsDirectional.symmetric(
                              horizontal: 6,
                              vertical: 1,
                            ),
                            decoration: BoxDecoration(
                              color: c.foreground.withValues(alpha: 0.07),
                              borderRadius: BorderRadius.circular(8),
                            ),
                            child: Text(
                              '$count',
                              style: t.xs.copyWith(
                                color: reevLegibleText(
                                  c.foregroundSubtle,
                                  c.sidebar,
                                  c.foreground,
                                ),
                              ),
                            ),
                          ),
                          const SizedBox(width: ReevSpacing.s1),
                          AnimatedRotation(
                            // A down chevron is symmetric, so the turn is the
                            // only thing that makes it point sideways, and a
                            // fixed sign turns it the same way in both
                            // directions: -0.25 points it right, which is
                            // forwards in English and backwards in Arabic.
                            turns: expanded
                                ? 0
                                : (Directionality.of(context) ==
                                        TextDirection.rtl
                                    ? 0.25
                                    : -0.25),
                            duration: context.motion.reduceMotion
                                ? Duration.zero
                                : ReevMotion.baseD,
                            child: Icon(
                              Icons.expand_more,
                              size: 16,
                              color: c.foregroundSubtle,
                            ),
                          ),
                        ],
                      );
                    }),
                  ),
                ),
              ),
            ),
          ),
        ),
        if (onNewChat != null)
          action(Icons.add_comment_outlined, newChatLabel, onNewChat),
        if (onMore != null) action(Icons.more_horiz, moreLabel, onMore),
      ],
    );
  }
}

/// A project: collapsible header plus its task rows, indented under it.
class ReevSidebarProjectSection extends StatelessWidget {
  const ReevSidebarProjectSection({
    super.key,
    required this.header,
    required this.expanded,
    required this.children,
  });
  final ReevSidebarProjectHeader header;
  final bool expanded;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final Widget body = expanded
        ? Padding(
            padding: const EdgeInsetsDirectional.only(start: 14),
            child: DecoratedBox(
              // Thin guide line ties the tasks to their project.
              decoration: BoxDecoration(
                border: BorderDirectional(
                  start: BorderSide(
                    color: context.colors.border.withValues(alpha: 0.6),
                  ),
                ),
              ),
              child: Padding(
                padding: const EdgeInsetsDirectional.only(start: 6),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: children,
                ),
              ),
            ),
          )
        : const SizedBox(width: double.infinity);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        header,
        ReevAnimatedSize(child: body),
      ],
    );
  }
}

/// One entry of the footer account menu. [separatorBefore] draws a divider
/// above it (original: separators before login and logout).
class ReevMenuEntry {
  const ReevMenuEntry({
    required this.id,
    required this.label,
    this.icon,
    this.shortcut,
    this.enabled = true,
    this.separatorBefore = false,
    this.onSelected,
  });
  final String id;
  final String label;
  final IconData? icon;
  final String? shortcut;
  final bool enabled;
  final bool separatorBefore;
  final VoidCallback? onSelected;
}

/// Sidebar footer (original WorkspaceSidebarFooter): flat avatar + name button
/// that opens the account menu, and a settings icon button at the end.
/// Layout: px 16, pt 8, pb 16. Name truncates to one line so a long name never
/// pushes the settings button out. All labels are passed in.
class ReevSidebarFooter extends StatelessWidget {
  const ReevSidebarFooter({
    super.key,
    required this.name,
    required this.menuLabel,
    required this.settingsLabel,
    this.avatar,
    this.entries = const [],
    this.onSettings,
    this.banner,
    this.trailing = const [],
    this.loading = false,
  });
  final String name;

  /// Semantic label of the menu trigger.
  final String menuLabel;
  final String settingsLabel;

  /// Avatar image; the first letter of [name] (or a user glyph) is the fallback.
  final ImageProvider? avatar;
  final List<ReevMenuEntry> entries;
  final VoidCallback? onSettings;
  final Widget? banner;

  /// Extra icon buttons before settings (web remote control trigger...).
  final List<Widget> trailing;

  /// Auth restore in progress: spinner instead of the guest glyph.
  final bool loading;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final r = context.shape.lgRadius;
    final initial = name.trim().isEmpty ? '' : name.trim()[0].toUpperCase();
    final avatarW = Container(
      width: 32,
      height: 32,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: c.background,
        shape: BoxShape.circle,
        image: avatar == null
            ? null
            : DecorationImage(image: avatar!, fit: BoxFit.cover),
      ),
      child: avatar != null
          ? null
          : loading
          ? const SizedBox(
              width: 16,
              height: 16,
              child: CircularProgressIndicator(strokeWidth: 2),
            )
          : initial.isEmpty
          ? Icon(Icons.person_outline, size: 16, color: c.foreground)
          : Text(initial, style: t.sm.copyWith(color: c.foreground)),
    );
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(16, 8, 16, 16),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (banner != null) ...[banner!, const SizedBox(height: 10)],
          Row(
            children: [
              Expanded(
                child: PopupMenuButton<String>(
                  tooltip: menuLabel,
                  enabled: entries.isNotEmpty,
                  color: c.menu,
                  elevation: 0,
                  shape: RoundedRectangleBorder(
                    borderRadius: context.shape.xlRadius,
                    side: BorderSide(color: context.glass.surfaceBorder),
                  ),
                  constraints: const BoxConstraints(
                    minWidth: 200,
                    maxWidth: 320,
                  ),
                  onSelected: (id) {
                    for (final e in entries) {
                      if (e.id == id) e.onSelected?.call();
                    }
                  },
                  itemBuilder: (_) => [
                    for (final e in entries) ...[
                      if (e.separatorBefore) const PopupMenuDivider(height: 8),
                      PopupMenuItem<String>(
                        value: e.id,
                        enabled: e.enabled,
                        height: ReevSpacing.minTouchTarget,
                        child: Row(
                          children: [
                            if (e.icon != null) ...[
                              Icon(e.icon, size: 16, color: c.foregroundSubtle),
                              const SizedBox(width: ReevSpacing.s2),
                            ],
                            Expanded(
                              child: Text(
                                e.label,
                                style: t.base.copyWith(color: c.foreground),
                              ),
                            ),
                            if (e.shortcut != null)
                              Text(
                                e.shortcut!,
                                style: t.xs.copyWith(
                                  color: reevLegibleText(
                                    c.foregroundSubtle,
                                    c.sidebar,
                                    c.foreground,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ],
                  ],
                  child: Semantics(
                    button: true,
                    label: menuLabel,
                    excludeSemantics: true,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(
                        minHeight: ReevSpacing.minTouchTarget,
                      ),
                      child: Row(
                        children: [
                          avatarW,
                          const SizedBox(width: ReevSpacing.s2),
                          Expanded(
                            child: BidiText(
                              name,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.base.copyWith(
                                color: c.foreground,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: ReevSpacing.s2),
              ...trailing,
              Semantics(
                button: true,
                enabled: onSettings != null,
                label: settingsLabel,
                onTap: onSettings,
                excludeSemantics: true,

                child: ReevFocusRing(
                  borderRadius: r,
                  child: InkWell(
                    onTap: onSettings,
                    borderRadius: r,
                    child: SizedBox(
                      width: ReevSpacing.minTouchTarget,
                      height: ReevSpacing.minTouchTarget,
                      child: Icon(
                        Icons.settings_outlined,
                        size: 18,
                        color: c.foregroundSubtle,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class ReevSidebarTaskData {
  const ReevSidebarTaskData({
    required this.id,
    required this.title,
    this.time,
    this.status,
    this.pinned = false,
    this.unread = false,
    this.waiting = false,
    this.waitingLabel,
    this.interactionKind = ReevInteractionKind.permission,
    this.interactionId,
    this.interactionToolName,
    this.hasAutoResolution = false,
    this.autoResolutionState,
    this.countdownVisibleAtMs,
    this.countdownDeadlineAtMs,
    this.snoozeLabel,
    this.onSnoozeCountdown,
    this.projectName,
  });
  final String id;
  final String title;
  final String? time;
  final Color? status;
  final bool pinned;
  final bool unread;

  /// Session blocked on a prompt; see [ReevSidebarTaskRow.waiting].
  final bool waiting;
  final String? waitingLabel;
  final ReevInteractionKind interactionKind;
  final int? countdownVisibleAtMs, countdownDeadlineAtMs;

  /// See [ReevSidebarTaskRow.interactionId]: the prompt the badge's tap stops,
  /// with the facts that decide whether it can.
  final String? interactionId, interactionToolName, autoResolutionState;
  final bool hasAutoResolution;
  final String? snoozeLabel;
  final Future<bool> Function(String interactionId)? onSnoozeCountdown;

  /// Set for rows listed outside their project (search, recents).
  final String? projectName;
}

class ReevSidebarProjectData {
  const ReevSidebarProjectData({
    required this.id,
    required this.name,
    required this.tasks,
    this.hostTag,
    this.pinned = false,
  });
  final String id;
  final String name;
  final List<ReevSidebarTaskData> tasks;
  final String? hostTag;
  final bool pinned;
  bool get unread => tasks.any((t) => t.unread);
}

/// The task list: PROJECTS (collapsible, each with its sessions and a count)
/// followed by chats that have no project. Expansion is local state; pass
/// [collapsedProjectIds] to start with some collapsed. Labels are passed in.
class ReevSidebarGroupedList extends StatefulWidget {
  const ReevSidebarGroupedList({
    super.key,
    required this.projects,
    required this.looseTasks,
    required this.projectsLabel,
    required this.chatsLabel,
    this.selectedTaskId,
    this.onSelectTask,
    this.onTaskLongPress,
    this.onNewChat,
    this.onMore,
    this.newChatLabel = '',
    this.moreLabel = '',
    this.collapsedProjectIds = const {},
    this.scrollable = false,
    this.padding = EdgeInsets.zero,
    this.onReorder,
    this.reorderHandleLabel = '',
  });
  final List<ReevSidebarProjectData> projects;

  /// When true the list owns its scroll view and builds rows lazily
  /// (ListView.builder over a flattened heading/project/task sequence).
  /// When false it stays a shrink-wrapped Column for embedding.
  final bool scrollable;

  /// Scroll padding, used only when [scrollable].
  final EdgeInsetsGeometry padding;

  /// Tasks and chats that belong to no project.
  final List<ReevSidebarTaskData> looseTasks;
  final String projectsLabel;
  final String chatsLabel;
  final String? selectedTaskId;
  final ValueChanged<String>? onSelectTask;
  final ValueChanged<String>? onTaskLongPress;
  final ValueChanged<String>? onNewChat;
  final ValueChanged<String>? onMore;
  final String newChatLabel;
  final String moreLabel;
  final Set<String> collapsedProjectIds;

  /// When set, every unpinned row carries a drag handle and can be dropped on
  /// another row of its own group. The callback gets the group, that group's
  /// drawn unpinned ids, the row that moved and the row it landed on; the
  /// caller owns the order, this list only reports the drop.
  final void Function(
      String groupId, List<String> drawn, String moved, String target)? onReorder;

  /// Accessible name for the drag handle.
  final String reorderHandleLabel;

  @override
  State<ReevSidebarGroupedList> createState() => _ReevSidebarGroupedListState();
}

class _ReevSidebarGroupedListState extends State<ReevSidebarGroupedList> {
  late final Set<String> _collapsed = {...widget.collapsedProjectIds};

  Widget _plainRow(ReevSidebarTaskData t, {Widget? dragHandle}) =>
      ReevSidebarTaskRow(
        title: t.title,
        time: t.time,
        status: t.status,
        pinned: t.pinned,
        unread: t.unread,
        waiting: t.waiting,
        waitingLabel: t.waitingLabel,
        interactionKind: t.interactionKind,
        interactionId: t.interactionId,
        interactionToolName: t.interactionToolName,
        hasAutoResolution: t.hasAutoResolution,
        autoResolutionState: t.autoResolutionState,
        countdownVisibleAtMs: t.countdownVisibleAtMs,
        countdownDeadlineAtMs: t.countdownDeadlineAtMs,
        snoozeLabel: t.snoozeLabel,
        onSnoozeCountdown: t.onSnoozeCountdown,
        projectName: t.projectName,
        selected: t.id == widget.selectedTaskId,
        dragHandle: dragHandle,
        onTap: widget.onSelectTask == null
            ? null
            : () => widget.onSelectTask!(t.id),
        onLongPress: widget.onTaskLongPress == null
            ? null
            : () => widget.onTaskLongPress!(t.id),
      );

  /// A row, and when reordering is on, the handle that starts a drag plus the
  /// target that accepts one. Pinned rows neither drag nor accept: they are
  /// their own section above the rest, so a drop across that line would look
  /// like it moved and then snap back.
  Widget _row(BuildContext context, ReevSidebarTaskData t,
      {String? groupId, List<String> drawn = const []}) {
    final reorder = widget.onReorder;
    if (reorder == null || t.pinned) return _plainRow(t);
    final group = groupId ?? '';
    return DragTarget<({String id, String group})>(
      onWillAcceptWithDetails: (d) => d.data.group == group && d.data.id != t.id,
      onAcceptWithDetails: (d) => reorder(group, drawn, d.data.id, t.id),
      builder: (context, candidate, rejected) =>
          _plainRow(t, dragHandle: _handle(context, t, group)),
    );
  }

  /// The drag handle. A press-and-move drag, not a long press: the row's long
  /// press already opens its menu, and a second long-press owner on the same
  /// row would make one of them unreachable.
  Widget _handle(BuildContext context, ReevSidebarTaskData t, String group) {
    final c = context.colors;
    final ty = context.typography;
    return Draggable<({String id, String group})>(
      data: (id: t.id, group: group),
      axis: Axis.vertical,
      feedback: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 220),
        child: Material(
          color: c.menu,
          elevation: 6,
          borderRadius: BorderRadius.circular(10),
          child: Padding(
            padding:
                const EdgeInsetsDirectional.symmetric(horizontal: 12, vertical: 8),
            child: BidiText(
              t.title,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: ty.sm.copyWith(color: c.foreground),
            ),
          ),
        ),
      ),
      child: Semantics(
        label: widget.reorderHandleLabel,
        button: true,
        child: Padding(
          key: ValueKey('sb.drag.${t.id}'),
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 4, vertical: 8),
          child: Icon(Icons.drag_handle, size: 16, color: c.foregroundSubtle),
        ),
      ),
    );
  }

  /// The group's drawn order, pinned rows left out: they are a section of
  /// their own and do not take part in the manual sequence.
  List<String> _drawn(ReevSidebarProjectData p) => _drawnOf(p.tasks);

  List<String> _drawnOf(List<ReevSidebarTaskData> tasks) =>
      [for (final t in tasks) if (!t.pinned) t.id];

  Widget _guided(BuildContext context, Widget row) => Padding(
    padding: const EdgeInsetsDirectional.only(start: 14),
    child: DecoratedBox(
      decoration: BoxDecoration(
        border: BorderDirectional(
          start: BorderSide(
            color: context.colors.border.withValues(alpha: 0.6),
          ),
        ),
      ),
      child: Padding(
        padding: const EdgeInsetsDirectional.only(start: 6),
        child: row,
      ),
    ),
  );

  Widget _lazy(BuildContext context) {
    // One CustomScrollView: each project is a sliver group (header + an
    // animated, lazily built task sliver) so only visible rows are built and
    // collapse/expand still animates the height.
    final slivers = <Widget>[];
    if (widget.projects.isNotEmpty) {
      slivers.add(SliverToBoxAdapter(child: ReevSidebarHeading(widget.projectsLabel)));
      for (final p in widget.projects) {
        final expanded = !_collapsed.contains(p.id);
        slivers.add(
          SliverMainAxisGroup(
            key: ValueKey('reev-sb-group-${p.id}'),
            slivers: [
              SliverToBoxAdapter(
                child: ReevSidebarProjectHeader(
                  name: p.name,
                  count: p.tasks.length,
                  expanded: expanded,
                  unread: p.unread,
                  pinned: p.pinned,
                  hostTag: p.hostTag,
                  newChatLabel: widget.newChatLabel,
                  moreLabel: widget.moreLabel,
                  onNewChat: widget.onNewChat == null
                      ? null
                      : () => widget.onNewChat!(p.id),
                  onMore: widget.onMore == null
                      ? null
                      : () => widget.onMore!(p.id),
                  onToggle: () => setState(() {
                    if (!_collapsed.remove(p.id)) _collapsed.add(p.id);
                  }),
                ),
              ),
              _ReevCollapsibleSliver(
                expanded: expanded,
                sliver: SliverList.builder(
                  itemCount: p.tasks.length,
                  itemBuilder: (context, i) => _guided(
                      context,
                      _row(context, p.tasks[i],
                          groupId: p.id, drawn: _drawn(p))),
                ),
              ),
            ],
          ),
        );
      }
    }
    if (widget.looseTasks.isNotEmpty) {
      slivers.add(SliverToBoxAdapter(child: ReevSidebarHeading(widget.chatsLabel)));
      slivers.add(
        SliverList.builder(
          itemCount: widget.looseTasks.length,
          itemBuilder: (context, i) => _row(context, widget.looseTasks[i],
              groupId: '', drawn: _drawnOf(widget.looseTasks)),
        ),
      );
    }
    return CustomScrollView(
      slivers: [SliverPadding(padding: widget.padding, sliver: SliverMainAxisGroup(slivers: slivers))],
    );
  }

  @override
  Widget build(BuildContext context) {
    if (widget.scrollable) return _lazy(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (widget.projects.isNotEmpty) ...[
          ReevSidebarHeading(widget.projectsLabel),
          for (final p in widget.projects)
            ReevSidebarProjectSection(
              expanded: !_collapsed.contains(p.id),
              header: ReevSidebarProjectHeader(
                name: p.name,
                count: p.tasks.length,
                expanded: !_collapsed.contains(p.id),
                unread: p.unread,
                pinned: p.pinned,
                hostTag: p.hostTag,
                newChatLabel: widget.newChatLabel,
                moreLabel: widget.moreLabel,
                onNewChat: widget.onNewChat == null
                    ? null
                    : () => widget.onNewChat!(p.id),
                onMore: widget.onMore == null
                    ? null
                    : () => widget.onMore!(p.id),
                onToggle: () => setState(() {
                  if (!_collapsed.remove(p.id)) _collapsed.add(p.id);
                }),
              ),
              children: [
                for (final t in p.tasks)
                  _row(context, t, groupId: p.id, drawn: _drawn(p))
              ],
            ),
        ],
        if (widget.looseTasks.isNotEmpty) ...[
          ReevSidebarHeading(widget.chatsLabel),
          for (final t in widget.looseTasks)
            _row(context, t, groupId: '', drawn: _drawnOf(widget.looseTasks)),
        ],
      ],
    );
  }
}

/// Collapses/expands a sliver with the same height animation as
/// [ReevAnimatedSize]: the child sliver is clipped to an animated fraction of
/// its extent, and not built at all while fully collapsed.
class _ReevCollapsibleSliver extends StatefulWidget {
  const _ReevCollapsibleSliver({required this.expanded, required this.sliver});
  final bool expanded;
  final Widget sliver;

  @override
  State<_ReevCollapsibleSliver> createState() => _ReevCollapsibleSliverState();
}

class _ReevCollapsibleSliverState extends State<_ReevCollapsibleSliver>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: ReevMotion.baseD,
    value: widget.expanded ? 1 : 0,
  );
  late final Animation<double> _curve = CurvedAnimation(
    parent: _c,
    curve: ReevMotion.curveOut,
  );

  @override
  void didUpdateWidget(_ReevCollapsibleSliver old) {
    super.didUpdateWidget(old);
    if (old.expanded == widget.expanded) return;
    if (context.motion.reduceMotion) {
      _c.value = widget.expanded ? 1 : 0;
    } else if (widget.expanded) {
      _c.forward();
    } else {
      _c.reverse();
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: _c,
    builder: (context, _) {
      if (_c.isDismissed) {
        return const SliverToBoxAdapter(child: SizedBox.shrink());
      }
      return _SliverSizeFactor(factor: _curve.value, sliver: widget.sliver);
    },
  );
}

class _SliverSizeFactor extends SingleChildRenderObjectWidget {
  const _SliverSizeFactor({required this.factor, required Widget sliver})
    : super(child: sliver);
  final double factor;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderSliverSizeFactor(factor);

  @override
  void updateRenderObject(BuildContext context, _RenderSliverSizeFactor r) {
    r.factor = factor;
  }
}

class _RenderSliverSizeFactor extends RenderProxySliver {
  _RenderSliverSizeFactor(this._factor);
  double _factor;
  set factor(double v) {
    if (v == _factor) return;
    _factor = v;
    markNeedsLayout();
  }

  @override
  void performLayout() {
    final c = child;
    if (c == null) {
      geometry = SliverGeometry.zero;
      return;
    }
    c.layout(constraints, parentUsesSize: true);
    final g = c.geometry!;
    if (_factor >= 1) {
      geometry = g;
      return;
    }
    final f = _factor.clamp(0.0, 1.0);
    final scrollExtent = g.scrollExtent * f;
    final paint = (scrollExtent - constraints.scrollOffset).clamp(
      0.0,
      g.paintExtent < constraints.remainingPaintExtent
          ? g.paintExtent
          : constraints.remainingPaintExtent,
    );
    geometry = SliverGeometry(
      scrollExtent: scrollExtent,
      paintExtent: paint,
      layoutExtent: paint,
      maxPaintExtent: scrollExtent,
      cacheExtent: g.cacheExtent,
      hasVisualOverflow: true,
    );
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final c = child;
    if (c == null || !c.geometry!.visible || geometry!.paintExtent <= 0) return;
    if (_factor >= 1) {
      context.paintChild(c, offset);
      return;
    }
    final size = constraints.axis == Axis.vertical
        ? Size(constraints.crossAxisExtent, geometry!.paintExtent)
        : Size(geometry!.paintExtent, constraints.crossAxisExtent);
    context.pushClipRect(
      needsCompositing,
      offset,
      Offset.zero & size,
      (context, offset) => context.paintChild(c, offset),
    );
  }

  @override
  bool hitTestChildren(
    SliverHitTestResult result, {
    required double mainAxisPosition,
    required double crossAxisPosition,
  }) {
    if (mainAxisPosition >= geometry!.paintExtent) return false;
    return super.hitTestChildren(
      result,
      mainAxisPosition: mainAxisPosition,
      crossAxisPosition: crossAxisPosition,
    );
  }
}
