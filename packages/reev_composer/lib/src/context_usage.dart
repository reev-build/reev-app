import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'context_breakdown_panel.dart';
import 'package:reev_state/reev_state.dart' hide Row;

/// 12345 -> 12.3K, 200000 -> 200K, 1500000 -> 1.5M (formatCompactTokenNumber).
String compactTokens(int n) {
  String f(double v, String u) {
    final r = v >= 100 ? v.round().toString() : v.toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');
    return '$r$u';
  }

  if (n >= 1000000) return f(n / 1000000, 'M');
  if (n >= 1000) return f(n / 1000, 'K');
  return '$n';
}

/// Reference contextUsage.tsx CACHE_HIT_RATE_DISPLAY_THRESHOLD: the popup only
/// shows a cache hit rate at or above this. The reference bypasses it in dev
/// builds only; there is no bypass here.
const double kCacheHitRateDisplayThreshold = 0.78;

/// Reference formatContextCacheHitRateLabel: null for unknown or below the
/// threshold, else the percent with at most one fraction digit.
String? cacheHitRateLabel(double? rate) {
  if (rate == null || !rate.isFinite) return null;
  if (rate < kCacheHitRateDisplayThreshold) return null;
  final t = (rate * 100).toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');
  return '$t%';
}

/// Context window indicator: a ring (used / size) in the toolbar; tap opens
/// the same summary the original shows ("12.3K/200K (6.2%)", title and
/// description). Hidden without usage, like the original.
class ComposerContextUsage extends StatelessWidget {
  const ComposerContextUsage({
    super.key,
    required this.usage,
    required this.title,
    required this.description,
    required this.semanticLabel,
    this.showEmpty = false,
    this.cacheHitRateTitle = 'Average cache hit rate',
    this.contextBreakdown,
    this.breakdownUnavailableLabel = 'Not counted',
    this.breakdownFailedLabel = 'Could not load the breakdown',
    this.breakdownEstimateLabel = 'Estimated from the last step',
  });

  /// Lazy loader for the per-source breakdown under the ring. Null leaves the
  /// popup exactly as it was: no panel, no fetch. Supplied, it fires when the
  /// popup opens, never at build time of the toolbar.
  final ContextBreakdownLoad? contextBreakdown;

  /// Words for the panel's three states. English defaults by the precedent of
  /// [cacheHitRateTitle]; the catalog pass replaces them.
  final String breakdownUnavailableLabel, breakdownFailedLabel, breakdownEstimateLabel;
  final TaskUsage? usage;

  /// Old-app toolbar draws the ring in every frame: with no usage it is a dim,
  /// empty, inert ring (no arc, no menu, no invented number).
  final bool showEmpty;
  final String title, description;

  /// Label of the cache hit rate row in the popup.
  final String cacheHitRateTitle;

  /// Whole localized sentence, e.g. "Context usage 12.3K of 200K".
  final String Function(String used, int total) semanticLabel;

  @override
  Widget build(BuildContext context) {
    final u = usage;
    if (u == null || u.size <= 0) {
      if (!showEmpty) return const SizedBox.shrink();
      return ExcludeSemantics(
        child: SizedBox(
          key: const ValueKey('context-usage-empty'),
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: CustomPaint(
              size: const Size.square(18),
              painter: _Ring(
                  fraction: 0,
                  track: context.colors.border,
                  color: context.colors.foregroundSubtle),
            ),
          ),
        ),
      );
    }
    final colors = context.colors;
    final pct = u.fraction;
    final used = compactTokens(u.used), total = compactTokens(u.size);
    final pctText = '${(pct * 100).toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '')}%';
    final tone = pct >= 0.9 ? colors.destructive : colors.foregroundSubtle;
    return PopupMenuButton<void>(
      tooltip: semanticLabel(used, u.size),
      padding: EdgeInsets.zero,
      color: const Color(0x00000000),
      elevation: 0,
      constraints: const BoxConstraints(minWidth: 240, maxWidth: 300),
      itemBuilder: (_) => [
        _UsageEntry(
          title: title,
          description: description,
          summary: '$used/$total ($pctText)',
          fraction: pct,
          cacheTitle: cacheHitRateTitle,
          cacheValue: cacheHitRateLabel(u.cacheHitRate),
          load: contextBreakdown,
          unavailableLabel: breakdownUnavailableLabel,
          failedLabel: breakdownFailedLabel,
          estimateLabel: breakdownEstimateLabel,
        )
      ],
      child: Semantics(
        button: true,
        label: semanticLabel(used, u.size),
        excludeSemantics: true,
        child: SizedBox(
          key: const ValueKey('context-usage'),
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: CustomPaint(
              size: const Size.square(18),
              painter: _Ring(fraction: pct, track: colors.border, color: tone),
            ),
          ),
        ),
      ),
    );
  }
}

class _Ring extends CustomPainter {
  _Ring({required this.fraction, required this.track, required this.color});
  final double fraction;
  final Color track, color;
  @override
  void paint(Canvas c, Size s) {
    final p = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.5
      ..strokeCap = StrokeCap.round;
    final r = Rect.fromLTWH(1.25, 1.25, s.width - 2.5, s.height - 2.5);
    c.drawArc(r, 0, math.pi * 2, false, p..color = track);
    if (fraction > 0) c.drawArc(r, -math.pi / 2, math.pi * 2 * fraction, false, p..color = color);
  }

  @override
  bool shouldRepaint(_Ring o) => o.fraction != fraction || o.color != color || o.track != track;
}

class _UsageEntry extends PopupMenuEntry<void> {
  const _UsageEntry(
      {required this.title,
      required this.description,
      required this.summary,
      required this.fraction,
      required this.cacheTitle,
      this.cacheValue,
      this.load,
      required this.unavailableLabel,
      required this.failedLabel,
      required this.estimateLabel});
  final String title, description, summary, cacheTitle;
  final double fraction;

  /// Null hides the row.
  final String? cacheValue;

  final ContextBreakdownLoad? load;
  final String unavailableLabel, failedLabel, estimateLabel;

  /// The panel never exceeds this, and scrolls inside it past that. It is
  /// chosen so the whole popup (148 with the cache row) stays under two
  /// thirds of a 320dp-tall window: 212 <= 213. About three rows are visible
  /// at that size and the rest scroll; on a normal phone window the clamp is
  /// what limits it, not the screen.
  static const double kBreakdownPanelMax = 64;

  @override
  double get height => (cacheValue == null ? 120 : 148) +
      (load == null ? 0 : kBreakdownPanelMax);
  @override
  bool represents(void value) => false;
  @override
  State<_UsageEntry> createState() => _UsageEntryState();
}

class _UsageEntryState extends State<_UsageEntry> {
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return ReevFakeGlass(
      borderRadius: context.shape.x3lRadius,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(widget.title, style: type.base.copyWith(color: colors.foreground, fontWeight: FontWeight.w600)),
          const SizedBox(height: ReevSpacing.s2),
          Text(widget.summary,
              textDirection: TextDirection.ltr, style: type.base.copyWith(color: colors.foreground)),
          const SizedBox(height: ReevSpacing.s2),
          ClipRRect(
            borderRadius: context.shape.fullRadius,
            child: LinearProgressIndicator(
              value: widget.fraction,
              minHeight: 6,
              color: colors.brand,
              backgroundColor: colors.border,
            ),
          ),
          const SizedBox(height: ReevSpacing.s2),
          Text(widget.description, style: type.sm.copyWith(color: colors.foregroundSubtle)),
          if (widget.cacheValue != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Flexible(
                    child: Text(widget.cacheTitle,
                        style: type.sm.copyWith(color: colors.foregroundSubtle))),
                const SizedBox(width: ReevSpacing.s3),
                Text(widget.cacheValue!,
                    key: const ValueKey('context-cache-hit-rate'),
                    textDirection: TextDirection.ltr,
                    style: type.sm.copyWith(color: colors.foreground)),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
