import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';

/// Press feedback for a tap target: the child scales down while a pointer is
/// held on it, and back up when the pointer lifts or the gesture is cancelled.
///
/// This is the reference's `active:scale-95` on the mobile project-sidebar
/// header buttons (MobileProjectSidebarHeader.tsx:40, 50, 84). Those buttons
/// carry `transition-colors` and no transform transition, so the reference's
/// scale SNAPS rather than animating; the default [duration] is therefore
/// [Duration.zero]. A surface whose reference animates the transform passes a
/// duration instead (ProjectSidebarListHeader.tsx:53, 66 is `transition-all`
/// with `active:scale-90`).
///
/// It listens for pointers rather than handling taps, so the child keeps its
/// own gesture handling and its hit area does not move; only the painting
/// scales. Under reduced motion the press state is kept and the transition is
/// dropped, which is what the reference's `motion-reduce:transition-none` does.
class ReevPressScale extends StatefulWidget {
  const ReevPressScale({
    super.key,
    required this.child,
    this.pressedScale = 0.95,
    this.duration = Duration.zero,
    this.enabled = true,
  });

  final Widget child;

  /// The scale while the pointer is down. The reference's values are 0.95 for
  /// the header buttons and 0.90 for the list-header buttons.
  final double pressedScale;

  /// How long the scale takes to reach [pressedScale]. Zero matches a
  /// reference that transitions colour only.
  final Duration duration;

  /// When false the child never scales (for a disabled button).
  final bool enabled;

  @override
  State<ReevPressScale> createState() => _ReevPressScaleState();
}

class _ReevPressScaleState extends State<ReevPressScale> {
  bool _pressed = false;

  void _set(bool value) {
    if (!widget.enabled || _pressed == value) return;
    setState(() => _pressed = value);
  }

  @override
  Widget build(BuildContext context) {
    final motion = context.motion;
    final duration = motion.reduceMotion ? Duration.zero : widget.duration;
    final scale = _pressed ? widget.pressedScale : 1.0;
    return Listener(
      onPointerDown: (_) => _set(true),
      onPointerUp: (_) => _set(false),
      onPointerCancel: (_) => _set(false),
      // A zero duration means the reference snaps, so there is no implicit
      // animation to run: an AnimatedScale with Duration.zero still needs a
      // frame to settle and would leave one frame at the old scale.
      child: duration == Duration.zero
          ? Transform.scale(scale: scale, child: widget.child)
          : AnimatedScale(
              scale: scale,
              duration: duration,
              curve: motion.curve,
              child: widget.child,
            ),
    );
  }
}
