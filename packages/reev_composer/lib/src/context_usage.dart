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
    this.compressLabel,
    this.compressDescription,
    this.onCompress,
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
  /// empty ring (no arc, no invented number). It still opens the popup, which
  /// then carries the used count alone or, with nothing counted yet, the title
  /// and description: a control that draws itself and answers no press reads
  /// as a broken app.
  final bool showEmpty;
  final String title, description;

  /// Row 30: the popup's compression action. The reference offers it here
  /// (contextUsage.tsx:237 getContextCompressionCommand -> "/compact", wired at
  /// :280-281 and V4ComposerToolbar.tsx:1312-1313); ours made the user type the
  /// command by hand. Null hides the action.
  final String? compressLabel, compressDescription;
  final VoidCallback? onCompress;

  /// Label of the cache hit rate row in the popup.
  final String cacheHitRateTitle;

  /// Floor of the panel's clamp: the smallest window still gets a usable
  /// panel. The clamp itself is window-relative (see [breakdownPanelMaxFor]),
  /// so a phone with room shows all the rows and a short window scrolls.
  static const double kBreakdownPanelMin = 64;

  /// A fifth of the window height, never below [kBreakdownPanelMin]. At a
  /// 320dp-tall window that is 64, so the whole popup is 148 + 64 = 212, under
  /// two thirds of that window (213). At a normal phone window it is ~183,
  /// which fits all seven sources without scrolling.
  static double breakdownPanelMaxFor(BuildContext context) =>
      math.max(kBreakdownPanelMin, MediaQuery.sizeOf(context).height * 0.2);

  /// Whole localized sentence, e.g. "Context usage 12.3K of 200K".
  final String Function(String used, int total) semanticLabel;

  @override
  Widget build(BuildContext context) {
    final u = usage;
    final size = u?.size ?? 0;
    final usedTokens = u?.used ?? 0;
    // A window the host could not resolve arrives as maxTokens 0 while usedTokens is still the provider's
    // own count (engine: `win.unwrap_or(0)`). That is no fraction of anything, so the ring draws no arc,
    // but the count is real and the popup shows it. Only a session with no usage at all has no number.
    final known = size > 0;
    if (!known && !showEmpty) return const SizedBox.shrink();
    final colors = context.colors;
    final pct = known ? u!.fraction : 0.0;
    final used = compactTokens(usedTokens);
    final pctText = '${(pct * 100).toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '')}%';
    final tone = pct >= 0.9 ? colors.destructive : colors.foregroundSubtle;
    // The drawn badge is always a live control. It used to be a ring with no gesture in this state, so a
    // press did nothing at all and read as a broken app. With no window the popup carries the used count;
    // with no usage it carries the title and description. Neither invents a "0/200K" measurement.
    final label = known ? semanticLabel(used, size) : title;
    return PopupMenuButton<void>(
      tooltip: label,
      padding: EdgeInsets.zero,
      color: const Color(0x00000000),
      elevation: 0,
      constraints: const BoxConstraints(minWidth: 240, maxWidth: 300),
      itemBuilder: (_) => [
        _UsageEntry(
          title: title,
          description: description,
          summary: known ? '$used/${compactTokens(size)} ($pctText)' : (usedTokens > 0 ? used : null),
          fraction: known ? pct : null,
          cacheTitle: cacheHitRateTitle,
          cacheValue: known ? cacheHitRateLabel(u!.cacheHitRate) : null,
          load: known ? contextBreakdown : null,
          panelMax: breakdownPanelMaxFor(context),
          unavailableLabel: breakdownUnavailableLabel,
          failedLabel: breakdownFailedLabel,
          estimateLabel: breakdownEstimateLabel,
          compressLabel: compressLabel,
          compressDescription: compressDescription,
          onCompress: onCompress,
        )
      ],
      child: Semantics(
        button: true,
        label: label,
        excludeSemantics: true,
        child: SizedBox(
          key: ValueKey(known ? 'context-usage' : 'context-usage-empty'),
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
      this.panelMax = ComposerContextUsage.kBreakdownPanelMin,
      required this.unavailableLabel,
      required this.failedLabel,
      required this.estimateLabel,
      this.compressLabel,
      this.compressDescription,
      this.onCompress});
  final String title, description, cacheTitle;

  /// The measured line ("12.3K/200K (6.2%)"), or the used count alone when the window is unknown, or
  /// null when nothing has been counted yet. Null draws no bar either: a fraction of an unknown window
  /// is not a measurement.
  final String? summary;
  final double? fraction;

  /// Null hides the row.
  final String? cacheValue;

  final ContextBreakdownLoad? load;
  final String unavailableLabel, failedLabel, estimateLabel;
  final String? compressLabel, compressDescription;
  final VoidCallback? onCompress;

  /// How much room the panel was given, decided once in the popup's
  /// itemBuilder where the window is known.
  final double panelMax;

  @override
  double get height =>
      (summary == null ? 84 : (cacheValue == null ? 120 : 148)) +
      (load == null ? 0 : panelMax) +
      (compressLabel == null ? 0 : 56);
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
          if (widget.summary != null) ...[
            Text(widget.summary!,
                textDirection: TextDirection.ltr, style: type.base.copyWith(color: colors.foreground)),
            const SizedBox(height: ReevSpacing.s2),
          ],
          // The bar is a fraction of the window. With no window there is no fraction, and an empty bar
          // would read as "0% used", which is a measurement nobody made.
          if (widget.fraction != null) ...[
            ClipRRect(
              borderRadius: context.shape.fullRadius,
              child: LinearProgressIndicator(
                value: widget.fraction!,
                minHeight: 6,
                color: colors.brand,
                backgroundColor: colors.border,
              ),
            ),
            const SizedBox(height: ReevSpacing.s2),
          ],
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
          // The per-source breakdown, under the cache row: the reference
          // draws it in the same popup, and it fetches when the popup opens
          // because this entry only builds then.
          if (widget.compressLabel != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            ReevButton(
              key: const ValueKey('context-compress'),
              label: widget.compressLabel!,
              variant: ReevButtonVariant.secondary,
              size: ReevButtonSize.compact,
              onPressed: widget.onCompress == null
                  ? null
                  : () {
                      Navigator.of(context).pop();
                      widget.onCompress!();
                    },
            ),
            if (widget.compressDescription != null) ...[
              const SizedBox(height: 4),
              Text(widget.compressDescription!,
                  style: type.sm.copyWith(color: colors.foregroundSubtle)),
            ],
          ],
          if (widget.load != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            ConstrainedBox(
              constraints: BoxConstraints(maxHeight: widget.panelMax),
              child: SingleChildScrollView(
                child: ContextBreakdownSlot(
                  load: widget.load,
                  unavailableLabel: widget.unavailableLabel,
                  failedLabel: widget.failedLabel,
                  estimateLabel: widget.estimateLabel,
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
