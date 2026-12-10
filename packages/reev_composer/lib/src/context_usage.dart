import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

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
  return percentRun(t);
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
    this.breakdownEstimateLabel =
        'Estimated from the assembled request, not a provider count',
    this.providerCaption =
        'Used in the last request, as counted by the provider (input + cache read + cache write)',
    this.estimateCaption = 'Estimated after a compaction, not a provider count',
    this.noProviderCountLabel =
        'No provider count yet. Nothing has been measured in this session',
  });

  /// Lazy loader for the per-source breakdown under the ring. Null leaves the
  /// popup exactly as it was: no panel, no fetch. Supplied, it fires when the
  /// popup opens, never at build time of the toolbar.
  final ContextBreakdownLoad? contextBreakdown;

  /// Words for the panel's three states. English defaults by the precedent of
  /// [cacheHitRateTitle]; the catalog pass replaces them.
  final String breakdownUnavailableLabel, breakdownFailedLabel, breakdownEstimateLabel;

  /// Where the used/total line comes from, in words. usedTokens is
  /// provider-reported (input + cache read + cache write on the last step,
  /// engine.rs:1907); the breakdown under it is a local chars/3 estimate
  /// (engine.rs:3706). Two numbers from two sources in one popup read as one
  /// measurement unless the popup says otherwise, so each carries its own line.
  final String providerCaption;

  /// The same line when the count is not the provider's: after a compaction the
  /// engine replaces `usedTokens` with its own estimate of the rewritten view
  /// and marks the window `estimate` (engine.rs:3771, v4_bridge.rs:1007).
  final String estimateCaption;

  /// Stands in for the used/total line before the first response of a session,
  /// when the provider has counted nothing yet and usedTokens is absent rather
  /// than zero. A zero there would say the context is empty, which nobody
  /// measured.
  final String noProviderCountLabel;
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
          // The breakdown does not depend on the window: it is the engine's own
          // local estimate of what it assembled, and it exists before the first
          // response. Gating it on a resolved window hid it exactly in the
          // session where a user most wants to know what is filling the context.
          load: contextBreakdown,
          providerCaption: providerCaption,
          estimateCaption: estimateCaption,
          source: usage?.source,
          noProviderCountLabel: noProviderCountLabel,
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
      this.providerCaption = '',
      this.estimateCaption = '',
      this.source,
      this.noProviderCountLabel,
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

  /// One line under the summary naming where that number came from, and the
  /// line that stands in for it when no provider has counted anything yet.
  final String providerCaption;

  /// The line for every count the provider did not produce, and the label the
  /// count arrived with. See [_provenanceCaption] for why the default is this
  /// one and not the provider's.
  final String estimateCaption;
  final String? source;
  final String? noProviderCountLabel;

  /// Which caption [summary] gets. Only `provider` lets the screen name the
  /// provider; `estimate`, an unrecognised label, and no label at all fall to
  /// [estimateCaption]. The two errors are not equal: claiming the provider for
  /// a local estimate is a false claim about where a number came from, while
  /// calling a provider count an estimate is a weaker claim about the same
  /// number. Fail toward the weaker one - and do not "fix" this default back to
  /// the provider, which is the mistake this comment exists to prevent.
  String get _provenanceCaption =>
      source == 'provider' ? providerCaption : estimateCaption;
  final String unavailableLabel, failedLabel, estimateLabel;
  final String? compressLabel, compressDescription;
  final VoidCallback? onCompress;

  /// How much room the panel was given, decided once in the popup's
  /// itemBuilder where the window is known.
  final double panelMax;

  /// Line heights and the room text gets, used to budget [height]. The entry is
  /// laid out at a fixed height before any of it is measured, so a wrapped line
  /// has to be counted here or the content overflows the box it was given.
  static const double _baseLine = 22, _smLine = 18, _xsLine = 16;
  static const double _textWidth = 300 - ReevSpacing.s4 * 2;

  /// Conservative wrapped-line count for [text] at [px] per character. Latin
  /// and Arabic both run about 5.5-6px per character at these sizes; erring
  /// high costs a few pixels of empty glass, erring low overflows.
  static int _lines(String text, double px) =>
      math.max(1, (text.length * px / _textWidth).ceil());

  @override
  double get height {
    var h = ReevSpacing.s4 * 2; // the glass padding, top and bottom
    h += _baseLine + ReevSpacing.s2; // title
    if (summary != null) {
      h += _baseLine; // the measured line
      if (_provenanceCaption.isNotEmpty) {
        h += ReevSpacing.s1 + _lines(_provenanceCaption, 5.5) * _xsLine;
      }
      h += ReevSpacing.s2;
    } else if (noProviderCountLabel != null) {
      h += _lines(noProviderCountLabel!, 6) * _smLine + ReevSpacing.s2;
    }
    if (fraction != null) h += 6 + ReevSpacing.s2;
    h += _lines(description, 6) * _smLine;
    if (cacheValue != null) {
      h += ReevSpacing.s2 + _smLine;
      if (load != null) h += 1 + ReevSpacing.s2; // the rule and its padding
    }
    if (compressLabel != null) {
      h += ReevSpacing.s2 + 40;
      if (compressDescription != null) {
        h += 4 + _lines(compressDescription!, 6) * _smLine;
      }
    }
    if (load != null) h += ReevSpacing.s2 + panelMax;
    return h;
  }
  @override
  bool represents(void value) => false;
  @override
  State<_UsageEntry> createState() => _UsageEntryState();
}

class _UsageEntryState extends State<_UsageEntry> {
  @override
  Widget build(BuildContext context) {
    // The bar and the rows under it are one read, not two: the builder owns the
    // fetch and both are drawn from what it answers (ContextBreakdownBuilder in
    // context_breakdown_panel.dart).
    final load = widget.load;
    if (load == null) return _body(context, null);
    return ContextBreakdownBuilder(
        load: load, builder: (ctx, b) => _body(ctx, b));
  }

  Widget _body(BuildContext context, ContextBreakdownState? breakdown) {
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
            if (widget._provenanceCaption.isNotEmpty) ...[
              const SizedBox(height: ReevSpacing.s1),
              Text(widget._provenanceCaption,
                  key: ValueKey(widget.source == 'provider'
                      ? 'context-provider-caption'
                      : 'context-estimate-caption'),
                  style: type.xs.copyWith(color: colors.foregroundSubtle)),
            ],
            const SizedBox(height: ReevSpacing.s2),
          ] else if (widget.noProviderCountLabel != null) ...[
            // Nothing counted yet is a state, not a zero: it says so in words
            // where the measurement would have been.
            Text(widget.noProviderCountLabel!,
                key: const ValueKey('context-no-provider-count'),
                style: type.sm.copyWith(color: colors.foregroundSubtle)),
            const SizedBox(height: ReevSpacing.s2),
          ],
          // The bar is a fraction of the window. With no window there is no fraction, and an empty bar
          // would read as "0% used", which is a measurement nobody made.
          if (widget.fraction != null) ...[
            // Divided by source, from the rows below (row 131). The reference
            // segments this bar with the breakdown's own shares
            // (contextUsage.tsx:206-215, drawn at :1013-1018), so the colour in the bar is
            // the colour of the swatch beside the row that explains it.
            ContextBreakdownBar(
              rows: breakdown?.rows ?? const [],
              fraction: widget.fraction!,
            ),
            const SizedBox(height: ReevSpacing.s2),
          ],
          Text(widget.description, style: type.sm.copyWith(color: colors.foregroundSubtle)),
          // The per-source breakdown, directly under the description and above
          // the cache row: the reference draws it in that place
          // (contextUsage.tsx:1022-1058), and it fetches when the popup opens
          // because this entry only builds then.
          if (widget.load != null && breakdown != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            ConstrainedBox(
              constraints: BoxConstraints(maxHeight: widget.panelMax),
              child: SingleChildScrollView(
                child: ContextBreakdownPanel(
                  rows: breakdown.rows ?? const [],
                  unavailableLabel: widget.unavailableLabel,
                  failedLabel: widget.failedLabel,
                  estimateLabel: widget.estimateLabel,
                  loading: breakdown.loading,
                  failed: breakdown.failed,
                ),
              ),
            ),
          ],
          if (widget.cacheValue != null) ...[
            // The reference separates the cache rate from the block above it with
            // a top rule and padding (contextUsage.tsx:1052-1054): without one,
            // the rate reads as another line of the estimate note.
            Container(
              margin: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              padding: widget.load == null
                  ? EdgeInsets.zero
                  : const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              decoration: widget.load == null
                  ? null
                  : BoxDecoration(
                      border: Border(
                        top: BorderSide(color: colors.border),
                      ),
                    ),
              child: Row(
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
            ),
          ],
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
        ],
      ),
    );
  }
}
