import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'context_usage.dart' show compactTokens;

/// Turns a hub source key into words a person reads: `memoryInstructions` ->
/// "Memory instructions", `meta_user_context` -> "Meta user context".
///
/// Source keys are wire identifiers, and a wire identifier on screen is a bug
/// that survives review because it looks like a label. So the label is a
/// required field on [ContextBreakdownRowView] rather than something the panel
/// can fall back to a key for, and this function is the only place a key is
/// allowed to become text. The app passes the catalog's own names for the
/// sources it knows; this is the fallback for one the catalog has not named
/// yet, which is still words rather than an id.
String contextBreakdownLabel(String key) {
  final words = key
      .replaceAll(RegExp(r'[_\-]+'), ' ')
      .replaceAllMapped(RegExp('([a-z0-9])([A-Z])'), (m) => '${m[1]} ${m[2]}')
      .trim()
      .replaceAll(RegExp(r'\s+'), ' ')
      .toLowerCase();
  if (words.isEmpty) return key;
  return words[0].toUpperCase() + words.substring(1);
}

/// One source row in the context breakdown. [tokens] is null when the hub did
/// not send a number for this source: the row then reads "not counted", because
/// a zero we were not given would be a claim we cannot support. That is a
/// different statement from a source the hub reported as zero, which stays 0.
class ContextBreakdownRowView {
  const ContextBreakdownRowView({
    required this.key,
    required this.label,
    this.tokens,
  });

  /// The row from a key alone, labelled by [contextBreakdownLabel]. Use this
  /// only when there is no localized name for the source yet; the words it
  /// produces are readable, which is the worst case, not the target.
  factory ContextBreakdownRowView.humanized(String key, {int? tokens}) =>
      ContextBreakdownRowView(
        key: key,
        label: contextBreakdownLabel(key),
        tokens: tokens,
      );

  /// Wire identifier of the source. Used for keys and tests, never drawn.
  final String key;

  /// What the row reads. Required: a row cannot exist without words to show.
  final String label;
  final int? tokens;
}

/// Loads the rows when the popup opens. Null means the call failed; the panel
/// then shows one line and no numbers.
typedef ContextBreakdownLoad = Future<List<ContextBreakdownRowView>?> Function();

/// A row's share of the measured breakdown, printed the way the reference
/// prints it (Intl percent, at most one fraction digit): 0.425 -> "42.5%",
/// 0.4 -> "40%". Null when nothing was measured, because a share of nothing has
/// no denominator to divide by and would be a number nobody measured.
String? breakdownShareLabel(int tokens, int total) {
  if (total <= 0) return null;
  final p = (tokens / total * 100)
      .toStringAsFixed(1)
      .replaceFirst(RegExp(r'\.0$'), '');
  return percentRun(p);
}

/// The denominator every share in the panel and every width in
/// [ContextBreakdownBar] is divided by: every source the hub measured, including
/// `system` and `tools`, which the engine marks outsideEstimate for compaction
/// (engine.rs:3717-3718). That is a choice, not something the wire states: it is
/// the reference's denominator (all of its segments) and it makes the shares sum
/// to 100, which is the one thing a reader can check by eye. Do not "fix" this
/// to outsideEstimate: the five rows would then add up to less than the whole and
/// the two largest sources would lose their share.
int contextBreakdownTotal(List<ContextBreakdownRowView> rows) =>
    rows.fold<int>(0, (sum, r) => sum + (r.tokens ?? 0));

/// One coloured stretch of [ContextBreakdownBar]: a source the hub measured,
/// with its share of [contextBreakdownTotal]. A row with no number is not a
/// segment, because a width for it would be a zero nobody measured.
class ContextUsageSegment {
  const ContextUsageSegment(this.key, this.tokens, this.share);

  /// The source's wire key; the bar's per-segment key and the panel's row key
  /// are built from it, so a wrong share is traceable to a named source.
  final String key;
  final int tokens;

  /// `tokens / total`, 0..1. The bar multiplies this by the used width and the
  /// panel prints the same number as a percentage, so the drawn share and the
  /// printed share cannot drift apart.
  final double share;
}

List<ContextUsageSegment> contextUsageSegments(
    List<ContextBreakdownRowView> rows) {
  final total = contextBreakdownTotal(rows);
  if (total <= 0) return const [];
  return [
    for (final r in rows)
      if ((r.tokens ?? 0) > 0)
        ContextUsageSegment(r.key, r.tokens!, r.tokens! / total),
  ];
}

/// The breakdown under the context ring, in the reference's order and shape
/// (contextUsage.tsx:1022-1058): a tone swatch, the source's name, and its
/// share of the breakdown, right-aligned.
///
/// Three things this deliberately does NOT do:
/// - it never invents a number: a source the hub omitted reads "not counted",
///   with a hollow swatch, rather than a zero;
/// - it never prints a per-source token count next to the popup's
///   provider-reported total. The reference dropped those for the same reason
///   its code gives at :1047 - two counts from two sources in one popup read as
///   one measurement, and a share does not invite that comparison;
/// - it never presents itself as the same kind of fact as the ring. The ring's
///   number is provider-reported tokens for the request that was sent; these
///   rows come from session/contextBreakdown, which estimates locally at
///   chars/3. The caption says so, because a user comparing the two deserves to
///   know they are different claims.
class ContextBreakdownPanel extends StatelessWidget {
  const ContextBreakdownPanel({
    super.key,
    required this.rows,
    required this.unavailableLabel,
    required this.failedLabel,
    required this.estimateLabel,
    this.loading = false,
    this.failed = false,
  });
  final List<ContextBreakdownRowView> rows;
  final String unavailableLabel, failedLabel, estimateLabel;
  final bool loading, failed;

  /// The reference's five-tone ramp, resolved here as the design system's seven
  /// context tones so every source keeps its own colour across themes.
  static List<Color> tonesFor(BuildContext context) {
    final d = context.domainColors;
    return [
      d.contextBreakdown1,
      d.contextBreakdown2,
      d.contextBreakdown3,
      d.contextBreakdown4,
      d.contextBreakdown5,
      d.contextBreakdown6,
      d.contextBreakdown7,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final subtle = type.sm.copyWith(color: colors.foregroundSubtle);
    if (failed) {
      return Text(failedLabel,
          key: const ValueKey('context-breakdown-failed'), style: subtle);
    }
    if (loading && rows.isEmpty) {
      return Text(estimateLabel,
          key: const ValueKey('context-breakdown-loading'),
          style: subtle.copyWith(color: colors.foregroundSubtle));
    }
    final tones = tonesFor(context);
    final total = contextBreakdownTotal(rows);
    return Column(
      key: const ValueKey('context-breakdown'),
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (var i = 0; i < rows.length; i++)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
            child: Row(
              children: [
                // The reference's swatch: an 8px rounded square. A source with
                // no number draws it hollow, so "not counted" is visible before
                // the word beside it is read.
                Container(
                  key: ValueKey('context-breakdown-swatch-${rows[i].key}'),
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(
                    color: rows[i].tokens == null
                        ? const Color(0x00000000)
                        : tones[i % tones.length],
                    borderRadius: BorderRadius.circular(2),
                    border: Border.all(color: colors.border),
                  ),
                ),
                const SizedBox(width: ReevSpacing.s2),
                Expanded(
                  child: Text(
                    rows[i].label,
                    style: subtle,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                const SizedBox(width: ReevSpacing.s3),
                Text(
                  // A share of the measured breakdown, or the words for a
                  // source that was not measured. With nothing measured at all
                  // there is no denominator, so the wire's own count stands in
                  // rather than a percentage of zero.
                  rows[i].tokens == null
                      ? unavailableLabel
                      : breakdownShareLabel(rows[i].tokens!, total) ??
                          compactTokens(rows[i].tokens!),
                  key: ValueKey('context-breakdown-${rows[i].key}'),
                  textDirection: TextDirection.ltr,
                  style: type.sm.copyWith(
                    color: rows[i].tokens == null
                        ? colors.foregroundSubtle
                        : colors.foreground,
                  ),
                ),
              ],
            ),
          ),
        const SizedBox(height: ReevSpacing.s2),
        Text(estimateLabel,
            key: const ValueKey('context-breakdown-estimate-note'),
            style: type.xs.copyWith(color: colors.foregroundSubtle)),
      ],
    );
  }
}

/// The usage bar the popup draws above the description, divided by source.
///
/// The reference draws one Progress whose `segments` are the breakdown's own
/// shares (contextUsage.tsx:206-215 buildContextUsageProgressSegments, fed
/// at :884-886 and drawn at :1013-1018), so the colours in the bar and the swatches beside the
/// rows are the same source in the same order. With nothing measured it stays
/// the plain fraction bar it has always been: an unsegmented bar is honest when
/// there is nothing to divide by, and a single segment coloured as if it were a
/// source would not be.
class ContextBreakdownBar extends StatelessWidget {
  const ContextBreakdownBar({
    super.key,
    required this.rows,
    required this.fraction,
  });

  /// The same rows the panel lists, from the same read. Never a second fetch.
  final List<ContextBreakdownRowView> rows;

  /// Used / window. Non-null: a fraction of an unknown window is not a
  /// measurement, so the caller draws no bar at all.
  final double fraction;

  static const double height = 6;

  /// A thousandth of the used width: the flex unit the segments and the
  /// remaining track are both measured in. Proportions come from the shares
  /// without asking the layout for a pixel width, because a popup measures its
  /// entry by intrinsic width and LayoutBuilder cannot answer that question.
  static const int _unit = 1000;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final segs = contextUsageSegments(rows);
    final filledUnits = (fraction.clamp(0.0, 1.0) * _unit).round();
    final tones = ContextBreakdownPanel.tonesFor(context);
    int unitsOf(double share) {
      final u = (share * filledUnits).round();
      return u < 1 ? 1 : u;
    }

    return ClipRRect(
      borderRadius: context.shape.fullRadius,
      child: SizedBox(
        height: height,
        child: Row(children: [
          if (segs.isEmpty) ...[
            // Nothing measured: the plain fraction bar, as before row 131.
            if (filledUnits > 0)
              Expanded(
                flex: filledUnits,
                child: ColoredBox(
                  key: const ValueKey('context-bar-filled'),
                  color: colors.brand,
                ),
              ),
          ] else
            for (var i = 0; i < segs.length; i++)
              Expanded(
                flex: unitsOf(segs[i].share),
                child: ColoredBox(
                  key: ValueKey('context-segment-${segs[i].key}'),
                  color: tones[i % tones.length],
                ),
              ),
          Expanded(
            // A full window still keeps a hairline of track, because a flex of
            // zero draws nothing and would read as a bar that ended early.
            flex: filledUnits >= _unit ? 1 : _unit - filledUnits,
            child: ColoredBox(color: colors.border),
          ),
        ]),
      ),
    );
  }
}

/// What a breakdown read produced, in the one place both the bar and the list
/// read it from.
class ContextBreakdownState {
  const ContextBreakdownState({
    required this.rows,
    required this.loading,
    required this.failed,
  });

  /// Null until the read answers, and still null when it failed.
  final List<ContextBreakdownRowView>? rows;
  final bool loading;
  final bool failed;
}

/// Loads the breakdown once and hands it to [builder].
///
/// This exists so the bar and the rows under it cannot be drawn from two
/// different reads: one fetch, one list, one total. It fetches when the popup
/// opens (it is built inside the popup entry, so opening the popup is what
/// triggers it) and never at build time of the toolbar - a breakdown cached
/// from build time would be a stale number shown as a fresh one.
class ContextBreakdownBuilder extends StatefulWidget {
  const ContextBreakdownBuilder({
    super.key,
    required this.load,
    required this.builder,
  });

  final ContextBreakdownLoad? load;
  final Widget Function(BuildContext context, ContextBreakdownState state)
      builder;

  @override
  State<ContextBreakdownBuilder> createState() =>
      _ContextBreakdownBuilderState();
}

class _ContextBreakdownBuilderState extends State<ContextBreakdownBuilder> {
  List<ContextBreakdownRowView>? _rows;
  bool _failed = false;
  bool _loading = true;

  @override
  void initState() {
    super.initState();
    final load = widget.load;
    if (load == null) {
      _loading = false;
      _failed = true;
      return;
    }
    load().then((rows) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _rows = rows;
        _failed = rows == null;
      });
    }).catchError((Object _) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _failed = true;
      });
    });
  }

  @override
  Widget build(BuildContext context) => widget.builder(
        context,
        ContextBreakdownState(rows: _rows, loading: _loading, failed: _failed),
      );
}

/// The panel on its own, for a caller that wants nothing above it. The popup
/// uses [ContextBreakdownBuilder] directly so its bar and its rows share a read.
class ContextBreakdownSlot extends StatelessWidget {
  const ContextBreakdownSlot({
    super.key,
    required this.load,
    required this.unavailableLabel,
    required this.failedLabel,
    required this.estimateLabel,
  });

  final ContextBreakdownLoad? load;
  final String unavailableLabel, failedLabel, estimateLabel;

  @override
  Widget build(BuildContext context) => ContextBreakdownBuilder(
        load: load,
        builder: (ctx, b) => ContextBreakdownPanel(
          rows: b.rows ?? const [],
          unavailableLabel: unavailableLabel,
          failedLabel: failedLabel,
          estimateLabel: estimateLabel,
          loading: b.loading,
          failed: b.failed,
        ),
      );
}
