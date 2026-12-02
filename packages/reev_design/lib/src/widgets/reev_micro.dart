import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import 'reev_button.dart';
import 'reev_motion_widgets.dart';
import '../tokens/reev_legible.dart';

/// Micro-interactions for the polish pass: send button, approval card and
/// streaming cursor. All motion goes through ReevMotion and stops under
/// MediaQuery.disableAnimations.

// ---------------------------------------------------------------------------
// Send button
// ---------------------------------------------------------------------------

enum ReevSendState { idle, sending, sent }

/// The composer send button: a 44 hit area with a 36 visual circle.
/// Press shrinks to 90%, sending swaps in a progress arc, sent pops a check.
/// Under reduced motion there is no scale or pop; state swaps are instant.
class ReevSendButton extends StatefulWidget {
  const ReevSendButton({
    super.key,
    this.state = ReevSendState.idle,
    this.onPressed,
    this.semanticLabel = 'Send',
  });

  final ReevSendState state;
  final VoidCallback? onPressed;
  final String semanticLabel;

  @override
  State<ReevSendButton> createState() => _ReevSendButtonState();
}

class _ReevSendButtonState extends State<ReevSendButton>
    with TickerProviderStateMixin {
  late final AnimationController _press;
  late final AnimationController _pop;

  @override
  void initState() {
    super.initState();
    _press = AnimationController(vsync: this, duration: ReevMotion.fastD);
    _pop = AnimationController(vsync: this, duration: ReevMotion.baseD);
    if (widget.state == ReevSendState.sent) _pop.value = 1;
  }

  @override
  void didUpdateWidget(ReevSendButton old) {
    super.didUpdateWidget(old);
    if (widget.state == ReevSendState.sent && old.state != ReevSendState.sent) {
      _pop.forward(from: 0);
    }
    if (widget.state != ReevSendState.sent) _pop.value = 0;
  }

  @override
  void dispose() {
    _press.dispose();
    _pop.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final reduce = context.motion.reduceMotion;
    final enabled =
        widget.state == ReevSendState.idle && widget.onPressed != null;
    final bg = enabled ? colors.primary : colors.primary.withValues(alpha: 0.4);
    Widget child = switch (widget.state) {
      ReevSendState.idle => Icon(
        Icons.arrow_upward_rounded,
        size: 18,
        color: colors.primaryForeground,
      ),
      ReevSendState.sending => SizedBox.square(
        dimension: 16,
        child: CircularProgressIndicator(
          strokeWidth: 2,
          // Static arc under reduced motion: no ticker.
          value: reduce ? 0.3 : null,
          color: colors.primaryForeground,
        ),
      ),
      ReevSendState.sent => Icon(
        Icons.check_rounded,
        size: 18,
        color: colors.primaryForeground,
      ),
    };
    if (widget.state == ReevSendState.sent && !reduce) {
      child = ScaleTransition(
        scale: CurvedAnimation(parent: _pop, curve: ReevMotion.curveOut),
        child: child,
      );
    }
    return Semantics(
      button: true,
      enabled: enabled,
      label: switch (widget.state) {
        ReevSendState.idle => widget.semanticLabel,
        ReevSendState.sending => 'Sending',
        ReevSendState.sent => 'Sent',
      },
      child: GestureDetector(
        // A confirmed send thumps (ReevHapticKind doctrine).
        onTap: enabled
            ? () {
                ReevHaptics.fire(ReevHapticKind.medium);
                widget.onPressed!();
              }
            : null,
        onTapDown: enabled && !reduce ? (_) => _press.forward() : null,
        onTapUp: enabled && !reduce ? (_) => _press.reverse() : null,
        onTapCancel: enabled && !reduce ? () => _press.reverse() : null,
        behavior: HitTestBehavior.opaque,
        child: SizedBox.square(
          dimension: ReevSpacing.minTouchTarget,
          child: Center(
            child: AnimatedBuilder(
              animation: _press,
              child: Container(
                width: 36,
                height: 36,
                decoration: BoxDecoration(color: bg, shape: BoxShape.circle),
                child: Center(child: child),
              ),
              builder: (context, c) => Transform.scale(
                scale: reduce ? 1 : 1 - 0.1 * _press.value,
                child: c,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------------------
// Approval card
// ---------------------------------------------------------------------------

/// Card asking the user to approve or deny an action. On first appearance
/// the border pulses twice with the accent color, then rests; under reduced
/// motion the border is static. Actions are compact buttons with 44 hit
/// areas; layout is directional.
class ReevApprovalCard extends StatefulWidget {
  const ReevApprovalCard({
    super.key,
    required this.title,
    this.body,
    this.approveLabel = 'Approve',
    this.denyLabel = 'Deny',
    this.onApprove,
    this.onDeny,
    this.icon,
  });

  final String title;
  final String? body;
  final String approveLabel;
  final String denyLabel;
  final VoidCallback? onApprove;
  final VoidCallback? onDeny;
  final Widget? icon;

  @override
  State<ReevApprovalCard> createState() => _ReevApprovalCardState();
}

class _ReevApprovalCardState extends State<ReevApprovalCard>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pulse;

  @override
  void initState() {
    super.initState();
    _pulse = AnimationController(vsync: this, duration: ReevMotion.pulseD * 2);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _pulse.stop();
    } else if (!_pulse.isAnimating && !_pulse.isCompleted) {
      _pulse.forward();
    }
  }

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final glass = context.glass;
    final hc = MediaQuery.maybeOf(context)?.highContrast ?? false;
    return AnimatedBuilder(
      animation: _pulse,
      builder: (context, _) {
        final t = context.motion.reduceMotion
            ? 0.0
            : 0.5 * (1 - math.cos(2 * math.pi * 2 * _pulse.value)) * 0.7;
        return Container(
          padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
          decoration: BoxDecoration(
            color: glass.surfaceFill(hc),
            borderRadius: BorderRadius.circular(context.shape.lg),
            border: Border.all(
              color: Color.lerp(glass.surfaceBorder, colors.accent, t)!,
            ),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  widget.icon ??
                      Icon(
                        Icons.shield_outlined,
                        size: 18,
                        color: reevAccentOn(colors, colors.background),
                      ),
                  const SizedBox(width: ReevSpacing.s3),
                  Expanded(
                    child: Text(
                      widget.title,
                      style: typography.base.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              ),
              if (widget.body != null) ...[
                const SizedBox(height: ReevSpacing.s2),
                Text(
                  widget.body!,
                  style: typography.caption.copyWith(
                    color: colors.foregroundSubtle,
                  ),
                ),
              ],
              const SizedBox(height: ReevSpacing.s3),
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  ReevButton(
                    label: widget.denyLabel,
                    variant: ReevButtonVariant.ghost,
                    size: ReevButtonSize.compact,
                    onPressed: widget.onDeny,
                  ),
                  const SizedBox(width: ReevSpacing.s2),
                  ReevButton(
                    label: widget.approveLabel,
                    size: ReevButtonSize.compact,
                    onPressed: widget.onApprove,
                  ),
                ],
              ),
            ],
          ),
        );
      },
    );
  }
}

// ---------------------------------------------------------------------------
// Streaming cursor
// ---------------------------------------------------------------------------

/// Block cursor shown at the end of streaming text. Breathes between full
/// and 20% opacity on the pulse rhythm; static under reduced motion.
class ReevStreamingCursor extends StatefulWidget {
  const ReevStreamingCursor({super.key, this.color, this.height = 18});

  final Color? color;
  final double height;

  @override
  State<ReevStreamingCursor> createState() => _ReevStreamingCursorState();
}

class _ReevStreamingCursorState extends State<ReevStreamingCursor>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c;

  @override
  void initState() {
    super.initState();
    _c = AnimationController(vsync: this, duration: ReevMotion.pulseD);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _c.stop();
      _c.value = 0;
    } else {
      _c.repeat(reverse: true);
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final reduce = context.motion.reduceMotion;
    final cursor = Container(
      width: 8,
      height: widget.height,
      decoration: BoxDecoration(
        color:
            widget.color ??
            reevAccentOn(context.colors, context.colors.background),
        borderRadius: BorderRadius.circular(2),
      ),
    );
    return ExcludeSemantics(
      child: reduce
          ? cursor
          : AnimatedBuilder(
              animation: _c,
              child: cursor,
              builder: (context, c) =>
                  Opacity(opacity: 1 - 0.8 * _c.value, child: c),
            ),
    );
  }
}
