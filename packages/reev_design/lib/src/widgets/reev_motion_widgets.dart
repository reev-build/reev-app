import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';

/// Haptic moments used by the UI. Keep the set small so the feel is
/// consistent: selection for toggles and reorder steps, light for expand and
/// collapse, medium for lifting a row to reorder or a confirmed action.
enum ReevHapticKind { selection, light, medium }

/// Haptics with a global switch and an injectable sink (tests, platforms
/// without a motor). Never throws and does nothing when disabled.
abstract final class ReevHaptics {
  static bool enabled = true;

  /// Replace in tests or to route to a platform channel.
  static Future<void> Function(ReevHapticKind kind) sink = _platform;

  static Future<void> _platform(ReevHapticKind kind) => switch (kind) {
    ReevHapticKind.selection => HapticFeedback.selectionClick(),
    ReevHapticKind.light => HapticFeedback.lightImpact(),
    ReevHapticKind.medium => HapticFeedback.mediumImpact(),
  };

  static void fire(ReevHapticKind kind) {
    if (!enabled) return;
    try {
      sink(kind);
    } catch (_) {}
  }
}

/// Press feedback for tappable surfaces that do not take an InkWell splash
/// (glass strips, pill rows, jump pills, bar cards): the child dims to 55%
/// while the finger is down. The fade runs over [ReevMotion.fastD] and is
/// instant under reduced motion. Optional [haptic] fires with the tap.
class ReevPressable extends StatefulWidget {
  const ReevPressable({
    super.key,
    required this.child,
    this.onTap,
    this.haptic,
  });

  final Widget child;
  final VoidCallback? onTap;

  /// Fires when the tap lands, not on touch-down.
  final ReevHapticKind? haptic;

  @override
  State<ReevPressable> createState() => _ReevPressableState();
}

class _ReevPressableState extends State<ReevPressable> {
  bool _pressed = false;

  void _set(bool v) {
    if (v == _pressed) return;
    setState(() => _pressed = v);
  }

  @override
  Widget build(BuildContext context) {
    final enabled = widget.onTap != null;
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: enabled
          ? () {
              if (widget.haptic != null) ReevHaptics.fire(widget.haptic!);
              widget.onTap!();
            }
          : null,
      onTapDown: enabled ? (_) => _set(true) : null,
      onTapUp: enabled ? (_) => _set(false) : null,
      onTapCancel: enabled ? () => _set(false) : null,
      child: AnimatedOpacity(
        opacity: _pressed ? 0.55 : 1,
        duration: context.motion.effective(ReevMotion.fastD),
        child: widget.child,
      ),
    );
  }
}

/// Streaming text. The whole string is ONE Text (one paragraph layout per
/// frame at most). Only the newly appended tail fades in, over a short
/// window, so a fast token stream stays cheap on mid-range phones: appends
/// that arrive while a fade runs extend the tail instead of starting new
/// animations. Static under reduced motion. Shrinking text resets.
class ReevStreamingText extends StatefulWidget {
  const ReevStreamingText(
    this.text, {
    super.key,
    this.style,
    this.fade = ReevMotion.baseD,
    this.textAlign,
  });
  final String text;
  final TextStyle? style;
  final Duration fade;
  final TextAlign? textAlign;

  @override
  State<ReevStreamingText> createState() => _ReevStreamingTextState();
}

class _ReevStreamingTextState extends State<ReevStreamingText>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: widget.fade,
  );
  String _stable = '';

  @override
  void initState() {
    super.initState();
    _stable = widget.text;
  }

  @override
  void didUpdateWidget(ReevStreamingText old) {
    super.didUpdateWidget(old);
    final t = widget.text;
    if (t == old.text) return;
    if (!t.startsWith(_stable) || context.motion.reduceMotion) {
      _stable = t;
      return;
    }
    // Keep the previous tail fading; new characters join the tail.
    _c.forward(from: 0);
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  void _settle() {
    if (_c.isCompleted) _stable = widget.text;
  }

  @override
  Widget build(BuildContext context) {
    final base = widget.style ?? DefaultTextStyle.of(context).style;
    final t = widget.text;
    return RepaintBoundary(
      child: AnimatedBuilder(
        animation: _c,
        builder: (context, _) {
          _settle();
          final stable = t.startsWith(_stable) ? _stable : t;
          final tail = t.substring(stable.length);
          final a = tail.isEmpty
              ? 1.0
              : ReevMotion.curveOut.transform(_c.value);
          final color = base.color ?? const Color(0xFF000000);
          return Text.rich(
            TextSpan(
              style: base,
              children: [
                TextSpan(text: stable),
                if (tail.isNotEmpty)
                  TextSpan(
                    text: tail,
                    style: TextStyle(
                      color: color.withValues(alpha: color.a * a),
                    ),
                  ),
              ],
            ),
            textAlign: widget.textAlign,
          );
        },
      ),
    );
  }
}

/// Tool-card style expand/collapse. Height animates with a clipped
/// SizeTransition (no opacity layer over the children while the card is
/// settled), the body fades only while moving, and the body is not built
/// when fully collapsed. A haptic light tick fires on user toggles when
/// [haptics] is true. Reduced motion jumps straight to the end state.
class ReevExpandable extends StatefulWidget {
  const ReevExpandable({
    super.key,
    required this.expanded,
    required this.child,
    this.haptics = false,
  });
  final bool expanded;
  final Widget child;
  final bool haptics;

  @override
  State<ReevExpandable> createState() => _ReevExpandableState();
}

class _ReevExpandableState extends State<ReevExpandable>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: ReevMotion.baseD,
    value: widget.expanded ? 1 : 0,
  );

  @override
  void didUpdateWidget(ReevExpandable old) {
    super.didUpdateWidget(old);
    if (old.expanded == widget.expanded) return;
    if (widget.haptics) ReevHaptics.fire(ReevHapticKind.light);
    if (context.motion.reduceMotion) {
      _c.value = widget.expanded ? 1 : 0;
    } else {
      widget.expanded ? _c.forward() : _c.reverse();
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _c,
      builder: (context, child) {
        if (_c.isDismissed) return const SizedBox(width: double.infinity);
        final curved = CurvedAnimation(
          parent: _c,
          curve: ReevMotion.curveOut,
          reverseCurve: ReevMotion.curveIn,
        );
        final body = _c.isCompleted
            ? child!
            : FadeTransition(opacity: curved, child: child);
        return ClipRect(
          child: SizeTransition(
            sizeFactor: curved,
            alignment: AlignmentDirectional.topStart,
            child: body,
          ),
        );
      },
      child: RepaintBoundary(child: widget.child),
    );
  }
}

/// Page transition: the new page slides in from the reading-direction end
/// (right in LTR, left in RTL) by 22% of the width while fading, and the old
/// page moves a little the other way. Short (260 ms) and transform-only, so
/// it needs no blur or saveLayer beyond the fade. Shared by
/// [ReevPageSlideRoute], the app's TransitionsBuilder and the app's
/// slideRoute helper so every navigation animates identically.
Widget reevPageSlideTransition(
  BuildContext context,
  Animation<double> anim,
  Animation<double> secondary,
  Widget child,
) {
  if (context.motion.reduceMotion) {
    return FadeTransition(opacity: anim, child: child);
  }
  final rtl = Directionality.of(context) == TextDirection.rtl;
  final dx = rtl ? -0.22 : 0.22;
  final curved = CurvedAnimation(
    parent: anim,
    curve: ReevMotion.curveOut,
    reverseCurve: ReevMotion.curveIn,
  );
  final out = CurvedAnimation(
    parent: secondary,
    curve: ReevMotion.curveOut,
  );
  return SlideTransition(
    position: Tween(
      begin: Offset.zero,
      end: Offset(-dx * 0.3, 0),
    ).animate(out),
    child: SlideTransition(
      position: Tween(
        begin: Offset(dx, 0),
        end: Offset.zero,
      ).animate(curved),
      child: FadeTransition(opacity: curved, child: child),
    ),
  );
}

/// Page route using [reevPageSlideTransition].
class ReevPageSlideRoute<T> extends PageRouteBuilder<T> {
  ReevPageSlideRoute({
    required WidgetBuilder builder,
    super.settings,
    super.fullscreenDialog,
  }) : super(
         transitionDuration: ReevMotion.pageD,
         reverseTransitionDuration: ReevMotion.baseD,
         pageBuilder: (context, _, _) => builder(context),
         transitionsBuilder: reevPageSlideTransition,
       );
}

/// Pass to ReorderableListView.proxyDecorator:
/// `proxyDecorator: reevReorderProxy(context)`. The lifted row scales to 1.02
/// with a soft outside shadow (no blur layer on the row).
Widget Function(Widget, int, Animation<double>) reevReorderProxy(
  BuildContext context,
) {
  final radius = context.shape.xlRadius;
  return (child, index, animation) => AnimatedBuilder(
    animation: animation,
    builder: (context, _) {
      final t = ReevMotion.curveOut.transform(animation.value);
      return Transform.scale(
        scale: 1 + 0.02 * t,
        child: DecoratedBox(
          decoration: BoxDecoration(
            borderRadius: radius,
            boxShadow: [
              BoxShadow(
                color: const Color(0xFF000000).withValues(alpha: 0.28 * t),
                blurRadius: 14 * t,
                offset: Offset(0, 4 * t),
              ),
            ],
          ),
          child: Material(type: MaterialType.transparency, child: child),
        ),
      );
    },
  );
}

/// Call when a drag lifts a row.
void reevReorderLift() => ReevHaptics.fire(ReevHapticKind.medium);

/// Call each time the dragged row crosses into a new slot.
void reevReorderStep() => ReevHaptics.fire(ReevHapticKind.selection);

/// AnimatedSize that is reduced-motion safe. A zero-duration AnimatedSize
/// re-dirties its own layout and asserts, so under reduced motion the child is
/// returned as is (size changes are instant by construction).
class ReevAnimatedSize extends StatelessWidget {
  const ReevAnimatedSize({
    super.key,
    required this.child,
    this.alignment = AlignmentDirectional.topStart,
  });
  final Widget child;
  final AlignmentGeometry alignment;

  @override
  Widget build(BuildContext context) {
    if (context.motion.reduceMotion) return child;
    return AnimatedSize(
      duration: ReevMotion.baseD,
      curve: ReevMotion.curveOut,
      alignment: alignment,
      child: child,
    );
  }
}
