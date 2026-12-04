import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_colors.dart';
import '../tokens/reev_spacing.dart';

/// Live work duration in the reference's compact form: tenths of a second
/// under a minute, then minutes, then hours (`12.3s`, `2m 35.7s`, `1h 4m 3s`).
/// Ported verbatim from the reference `formatWorkingDurationLabel`.
String formatWorkingDurationLabel(int milliseconds) {
  final totalSeconds = (milliseconds < 0 ? 0 : milliseconds) / 1000;
  if (totalSeconds < 60) return '${totalSeconds.toStringAsFixed(1)}s';
  final minutes = totalSeconds ~/ 60;
  final seconds = totalSeconds - minutes * 60;
  if (minutes < 60) return '${minutes}m ${seconds.toStringAsFixed(1)}s';
  final hours = minutes ~/ 60;
  return '${hours}h ${minutes - hours * 60}m ${seconds.floor()}s';
}

/// The reference's live "Working" indicator (§41.23): a 3x3 grid of breathing
/// dots, a shimmering label, and the running duration ticking in tenths.
///
/// Motion is opacity and gradient position only, on the compositor; with
/// reduced motion everything holds still and the label is plain text.
/// Nothing here animates the composer or the rows around it: the two
/// controllers live in this widget's own state and repaint only this box.
class ReevWorkingIndicator extends StatefulWidget {
  const ReevWorkingIndicator({
    super.key,
    this.label = 'Working',
    this.since,
    this.durationMs,
    this.clock,
  });

  /// Localized "Working".
  final String label;

  /// Anchor for the live duration. Null with [durationMs] null shows the label
  /// with no duration, like the reference without `workStatus.durationMs`.
  final DateTime? since;

  /// Fixed duration (a projection value); [since] wins when both are given.
  final int? durationMs;

  /// Time source for the live duration; tests pin it. Defaults to the wall
  /// clock, which is what the reference reads.
  final DateTime Function()? clock;

  @override
  State<ReevWorkingIndicator> createState() => _ReevWorkingIndicatorState();
}

class _ReevWorkingIndicatorState extends State<ReevWorkingIndicator>
    with TickerProviderStateMixin {
  // Reference timings: 1.15s per dot breath, 2.4s per shimmer sweep, dots
  // delayed by column (140ms) and row (240ms).
  static const _breathMs = 1150;
  static const _shimmerMs = 2400;

  late final AnimationController _breath =
      AnimationController(vsync: this, duration: const Duration(milliseconds: _breathMs));
  late final AnimationController _shimmer =
      AnimationController(vsync: this, duration: const Duration(milliseconds: _shimmerMs));
  Timer? _tick;
  bool _reduceMotion = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reduceMotion = context.motion.reduceMotion;
    if (_reduceMotion) {
      _breath.stop();
      _shimmer.stop();
      _breath.value = 0;
      _shimmer.value = 0;
    } else {
      if (!_breath.isAnimating) _breath.repeat();
      if (!_shimmer.isAnimating) _shimmer.repeat();
    }
    _syncTick();
  }

  void _syncTick() {
    final want = !_reduceMotion && widget.since != null;
    if (want && _tick == null) {
      // The reference re-anchors locally every 200ms; tenths stay live while
      // the projection's whole-second value only arrives once a second.
      _tick = Timer.periodic(const Duration(milliseconds: 200), (_) {
        if (mounted) setState(() {});
      });
    } else if (!want) {
      _tick?.cancel();
      _tick = null;
    }
  }

  @override
  void didUpdateWidget(ReevWorkingIndicator old) {
    super.didUpdateWidget(old);
    _syncTick();
  }

  @override
  void dispose() {
    _tick?.cancel();
    _breath.dispose();
    _shimmer.dispose();
    super.dispose();
  }

  int? get _liveMs {
    final since = widget.since;
    if (since != null) {
      final ms = (widget.clock ?? DateTime.now)().difference(since).inMilliseconds;
      return ms < 0 ? 0 : ms;
    }
    return widget.durationMs;
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final ms = _liveMs;
    return Semantics(
      container: true,
      liveRegion: true,
      label: widget.label,
      child: ExcludeSemantics(
        child: RepaintBoundary(
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              _dots(colors.foregroundSubtle),
              const SizedBox(width: ReevSpacing.s2 + 2),
              Flexible(child: _label(colors)),
              if (ms != null) ...[
                const SizedBox(width: ReevSpacing.s2),
                Text(
                  formatWorkingDurationLabel(ms),
                  maxLines: 1,
                  style: TextStyle(
                    fontSize: 12.5,
                    height: 1.2,
                    color: colors.foregroundSubtle,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _dots(Color color) {
    return SizedBox(
      width: 3 * 4 + 2 * 3,
      height: 3 * 4 + 2 * 3,
      child: AnimatedBuilder(
        animation: _breath,
        builder: (context, _) => Column(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            for (var row = 0; row < 3; row++)
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  for (var col = 0; col < 3; col++)
                    _dot(color, col * 140 + row * 240),
                ],
              ),
          ],
        ),
      ),
    );
  }

  Widget _dot(Color color, int delayMs) {
    final opacity = _reduceMotion ? 0.6 : _breathOpacity(delayMs);
    return Container(
      width: 4,
      height: 4,
      decoration: BoxDecoration(
        color: color.withValues(alpha: opacity),
        borderRadius: BorderRadius.circular(1.5),
      ),
    );
  }

  /// The reference keyframes: 0.2 at the loop edges, 0.95 at 45%.
  double _breathOpacity(int delayMs) {
    final t = (_breath.value * _breathMs - delayMs) % _breathMs;
    final p = t / _breathMs;
    if (p <= 0.45) return 0.2 + (0.95 - 0.2) * (p / 0.45);
    return 0.95 - (0.95 - 0.2) * ((p - 0.45) / 0.55);
  }

  Widget _label(ReevColors colors) {
    const base = 0.55, peak = 0.98;
    final style = TextStyle(
      fontSize: 14.5,
      height: 1.25,
      fontWeight: FontWeight.w500,
      letterSpacing: 0.15,
    );
    if (_reduceMotion) {
      return Text(widget.label,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: style.copyWith(color: colors.foregroundSubtle));
    }
    return AnimatedBuilder(
      animation: _shimmer,
      builder: (context, _) {
        // A light band travelling across the word: the reference animates
        // background-position over a 200%-wide gradient.
        final p = _shimmer.value;
        return ShaderMask(
          blendMode: BlendMode.srcIn,
          shaderCallback: (bounds) => LinearGradient(
            begin: Alignment(-1.5 + 3 * p, 0),
            end: Alignment(0.5 + 3 * p, 0),
            colors: [
              colors.foregroundSubtle.withValues(alpha: base),
              colors.foregroundSubtle.withValues(alpha: base),
              colors.foreground.withValues(alpha: peak),
              colors.foregroundSubtle.withValues(alpha: base),
              colors.foregroundSubtle.withValues(alpha: base),
            ],
            stops: const [0, 0.4, 0.5, 0.6, 1],
          ).createShader(bounds),
          child: Text(widget.label,
              maxLines: 1, overflow: TextOverflow.ellipsis, style: style),
        );
      },
    );
  }
}
