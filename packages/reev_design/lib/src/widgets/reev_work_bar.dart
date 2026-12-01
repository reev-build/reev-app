import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_spacing.dart';
import 'reev_focus.dart';

/// Default behaviour of an agent work group (the tools/steps of one response).
/// auto: a live status bar while working; when the answer arrives the bar goes
/// away and the log stays collapsed behind the "Worked for" line.
/// expanded: the log is always open (bar still shows while working).
/// hidden: no bar and no toggle line, plain tool rows as before.
enum ReevWorkGroupMode { auto, expanded, hidden }

/// Whether a work group shows its log, before any manual toggle.
bool resolveWorkGroupExpanded(
  ReevWorkGroupMode mode, {
  required bool running,
}) => switch (mode) {
  ReevWorkGroupMode.auto => false,
  ReevWorkGroupMode.expanded => true,
  ReevWorkGroupMode.hidden => true,
};

const _purple = Color(0xFF8B5CF6);
const _teal = Color(0xFF2DD4BF);

/// Collapsed work group: dark pill, three dots at the start (they pulse in
/// sequence while [running], static when done), the current or last step title,
/// and a soft purple to teal glow along the bottom edge. Static under reduced
/// motion. Tapping it (optional) expands the group.
class ReevWorkBar extends StatefulWidget {
  const ReevWorkBar({
    super.key,
    required this.title,
    this.running = false,
    this.onTap,
    this.semanticLabel,
  });
  final String title;
  final bool running;
  final VoidCallback? onTap;
  final String? semanticLabel;

  @override
  State<ReevWorkBar> createState() => _ReevWorkBarState();
}

class _ReevWorkBarState extends State<ReevWorkBar>
    with TickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );

  /// Slow flow of the glow gradient along the edge.
  late final AnimationController _flow = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 3600),
  );

  void _sync() {
    final animate = widget.running && !context.motion.reduceMotion;
    if (animate) {
      if (!_c.isAnimating) _c.repeat();
      if (!_flow.isAnimating) _flow.repeat();
    } else {
      _c.stop();
      _c.value = 0;
      _flow.stop();
      _flow.value = 0;
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _sync();
  }

  @override
  void didUpdateWidget(ReevWorkBar old) {
    super.didUpdateWidget(old);
    _sync();
  }

  @override
  void dispose() {
    _c.dispose();
    _flow.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final r = context.shape.fullRadius;
    final animated = widget.running && !context.motion.reduceMotion;
    final bar = ClipRRect(
      borderRadius: r,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.panel,
          borderRadius: r,
          border: Border.all(color: context.glass.surfaceBorder),
        ),
        child: Stack(
          children: [
            // Purple wash from the start side, fading out.
            Positioned.fill(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: AlignmentDirectional.centerStart,
                    end: AlignmentDirectional.centerEnd,
                    colors: [
                      _purple.withValues(alpha: 0.14),
                      _purple.withValues(alpha: 0),
                    ],
                    stops: const [0, 0.7],
                  ),
                ),
              ),
            ),
            // Glow edge: soft band above a crisp 2dp line.
            Positioned.directional(
              textDirection: Directionality.of(context),
              start: 0,
              end: 0,
              bottom: 0,
              height: 12,
              child: AnimatedBuilder(
                animation: Listenable.merge([_c, _flow]),
                builder: (context, _) {
                  final breathe = animated
                      ? 0.75 + 0.25 * math.sin(_c.value * 2 * math.pi)
                      : 1.0;
                  return Column(
                    children: [
                      Expanded(
                        child: DecoratedBox(
                          decoration: BoxDecoration(
                            gradient: LinearGradient(
                              begin: Alignment.topCenter,
                              end: Alignment.bottomCenter,
                              colors: [
                                _teal.withValues(alpha: 0),
                                _purple.withValues(alpha: 0.16 * breathe),
                              ],
                            ),
                          ),
                        ),
                      ),
                      DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: animated
                              // Running: a seamless purple, teal, purple
                              // cycle that flows along the edge (start to
                              // end in either direction).
                              ? LinearGradient(
                                  begin: AlignmentDirectional(
                                    -1 + 2 * _flow.value,
                                    0,
                                  ),
                                  end: AlignmentDirectional(
                                    1 + 2 * _flow.value,
                                    0,
                                  ),
                                  tileMode: TileMode.repeated,
                                  colors: [
                                    _purple.withValues(alpha: 0.9 * breathe),
                                    _teal.withValues(alpha: 0.9 * breathe),
                                    _purple.withValues(alpha: 0.9 * breathe),
                                  ],
                                )
                              : LinearGradient(
                                  begin: AlignmentDirectional.centerStart,
                                  end: AlignmentDirectional.centerEnd,
                                  colors: [
                                    _purple.withValues(alpha: 0.9),
                                    _teal.withValues(alpha: 0.9),
                                    _teal.withValues(alpha: 0),
                                  ],
                                  stops: const [0, 0.6, 0.85],
                                ),
                        ),
                        child: const SizedBox(
                          height: 2,
                          width: double.infinity,
                        ),
                      ),
                    ],
                  );
                },
              ),
            ),
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(16, 0, 16, 0),
              child: SizedBox(
                height: 44,
                child: Row(
                  children: [
                    _Dots(controller: _c, running: widget.running),
                    const SizedBox(width: ReevSpacing.s3),
                    Expanded(
                      child: AnimatedSwitcher(
                        duration: context.motion.reduceMotion
                            ? Duration.zero
                            : const Duration(milliseconds: 220),
                        transitionBuilder: (child, a) => FadeTransition(
                          opacity: a,
                          child: SlideTransition(
                            position: Tween(
                              begin: const Offset(0, 0.4),
                              end: Offset.zero,
                            ).animate(a),
                            child: child,
                          ),
                        ),
                        layoutBuilder: (cur, prev) => Stack(
                          alignment: AlignmentDirectional.centerStart,
                          children: [...prev, ?cur],
                        ),
                        child: SizedBox(
                          key: ValueKey(widget.title),
                          width: double.infinity,
                          child: BidiText(
                            widget.title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: t.base.copyWith(
                              color: c.foreground,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
    return Semantics(
      button: widget.onTap != null,
      label: widget.semanticLabel ?? stripBidiControls(widget.title),
      liveRegion: widget.running,
      excludeSemantics: true,
      child: ReevFocusRing(
        borderRadius: r,
        child: RepaintBoundary(
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: widget.onTap,
            child: bar,
          ),
        ),
      ),
    );
  }
}

class _Dots extends StatelessWidget {
  const _Dots({required this.controller, required this.running});
  final AnimationController controller;
  final bool running;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    // Resting brightness ramps up toward the end (as in the design).
    const rest = [0.45, 0.65, 0.85];
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        return Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var i = 0; i < 3; i++) ...[
              if (i > 0) const SizedBox(width: 6),
              Container(
                width: 8,
                height: 8,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: c.foreground.withValues(
                    alpha: running && controller.isAnimating
                        ? 0.3 +
                              0.7 *
                                  math.pow(
                                    (math.sin(
                                              (controller.value - i / 3) *
                                                  2 *
                                                  math.pi,
                                            ) +
                                            1) /
                                        2,
                                    2,
                                  )
                        : rest[i],
                  ),
                ),
              ),
            ],
          ],
        );
      },
    );
  }
}

/// "Working for 12s" line above the bar. It is the toggle of the work group.
class ReevWorkingLine extends StatelessWidget {
  const ReevWorkingLine({
    super.key,
    required this.label,
    required this.expanded,
    required this.onToggle,
    this.running = false,
  });
  final String label;
  final bool expanded;
  final VoidCallback? onToggle;
  final bool running;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final r = context.shape.lgRadius;
    return Semantics(
      button: true,
      expanded: expanded,
      label: label,
      excludeSemantics: true,
      child: ReevFocusRing(
        borderRadius: r,
        child: InkWell(
          onTap: onToggle,
          borderRadius: r,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 4),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Flexible(
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: t.sm.copyWith(
                        color: c.foregroundSubtle,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                  const SizedBox(width: ReevSpacing.s1),
                  AnimatedRotation(
                    turns: expanded ? 0.5 : 0,
                    duration: context.motion.reduceMotion
                        ? Duration.zero
                        : const Duration(milliseconds: 160),
                    child: Icon(
                      Icons.expand_more,
                      size: 16,
                      color: c.foregroundSubtle,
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

/// One response's work. There is exactly ONE group per reply: it holds every
/// tool, step, explore and reasoning row of that reply in [children]; never
/// render several groups (or several bars) for one reply.
/// While [running]: the toggle line ("Working for N s"),
/// then ONE live status bar whose text follows [barTitle] (what the agent is
/// doing now), then the log ([children]) if open. When the answer arrives
/// ([running] false) the bar steps away: only the "Worked for N s" line stays
/// (collapsed log, expandable); the answer is rendered by the parent below.
/// [mode] sets the default; a manual toggle sticks until the run starts or
/// stops or [mode] changes. [ReevWorkGroupMode.hidden] renders only the plain
/// [children]. Pass [expanded] + [onExpandedChanged] to control from outside.
class ReevWorkGroup extends StatefulWidget {
  const ReevWorkGroup({
    super.key,
    required this.workingLabel,
    required this.barTitle,
    required this.children,
    this.running = false,
    this.mode = ReevWorkGroupMode.auto,
    this.expanded,
    this.onExpandedChanged,
  });
  final String workingLabel;

  /// Live one-line status of the current step ("Reading app.ts").
  final String barTitle;
  final List<Widget> children;
  final bool running;
  final ReevWorkGroupMode mode;
  final bool? expanded;
  final ValueChanged<bool>? onExpandedChanged;

  @override
  State<ReevWorkGroup> createState() => _ReevWorkGroupState();
}

class _ReevWorkGroupState extends State<ReevWorkGroup> {
  bool? _manual;

  bool get _expanded =>
      widget.expanded ??
      _manual ??
      resolveWorkGroupExpanded(widget.mode, running: widget.running);

  @override
  void didUpdateWidget(ReevWorkGroup old) {
    super.didUpdateWidget(old);
    if (old.running != widget.running || old.mode != widget.mode) {
      _manual = null;
    }
  }

  void _toggle() {
    final next = !_expanded;
    setState(() => _manual = next);
    widget.onExpandedChanged?.call(next);
  }

  @override
  Widget build(BuildContext context) {
    if (widget.mode == ReevWorkGroupMode.hidden) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: widget.children,
      );
    }
    final open = _expanded;
    final reduce = context.motion.reduceMotion;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        ReevWorkingLine(
          label: widget.workingLabel,
          expanded: open,
          onToggle: _toggle,
          running: widget.running,
        ),
        AnimatedSize(
          duration: reduce ? Duration.zero : const Duration(milliseconds: 200),
          alignment: AlignmentDirectional.topStart,
          curve: Curves.easeOutCubic,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (widget.running)
                ReevWorkBar(
                  title: widget.barTitle,
                  running: true,
                  onTap: _toggle,
                ),
              if (open) ...[
                if (widget.running) const SizedBox(height: ReevSpacing.s2),
                ...widget.children,
              ],
            ],
          ),
        ),
      ],
    );
  }
}
