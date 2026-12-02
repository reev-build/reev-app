import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import 'reev_feedback.dart';
import 'reev_panda.dart';
import 'reev_states.dart';

/// Usage dashboard: cost, tokens and cache hit by day, plus the recorder
/// metrics. Spec: docs/SPEC_USAGE.md.

/// One day's usage for the bar chart.
class ReevUsageDay {
  const ReevUsageDay({
    required this.label,
    required this.value,
    this.valueLabel,
  });
  final String label;

  /// Localized spoken value (e.g. "\$1.20"); the bar height alone is not
  /// readable by a screen reader.
  final String? valueLabel;

  /// Cost or token count for the day; the chart normalizes to the max.
  final double value;
}

/// One summary stat (cost, tokens, cache hit rate).
class ReevUsageStat {
  const ReevUsageStat({required this.label, required this.value, this.icon});
  final String label;
  final String value;
  final IconData? icon;
}

/// Stat cards in a wrapping row; each card is at least 152 wide so long
/// Arabic labels and 2.0x text scale wrap instead of clipping.
class ReevUsageSummary extends StatelessWidget {
  const ReevUsageSummary({super.key, required this.stats});

  final List<ReevUsageStat> stats;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final glass = context.glass;
    final hc = MediaQuery.maybeOf(context)?.highContrast ?? false;
    return LayoutBuilder(
      builder: (context, c) {
        final width =
            (c.maxWidth - ReevSpacing.s2 * (stats.length - 1)) / stats.length;
        return Wrap(
          spacing: ReevSpacing.s2,
          runSpacing: ReevSpacing.s2,
          children: [
            for (final s in stats)
              Container(
                width: width.clamp(152.0, c.maxWidth),
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                decoration: BoxDecoration(
                  color: glass.surfaceFill(hc),
                  borderRadius: BorderRadius.circular(context.shape.md),
                  border: Border.all(color: glass.surfaceBorder),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        if (s.icon != null) ...[
                          Icon(
                            s.icon,
                            size: 14,
                            color: colors.foregroundSubtle,
                          ),
                          const SizedBox(width: ReevSpacing.s1),
                        ],
                        Expanded(
                          child: Text(
                            s.label,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: typography.caption.copyWith(
                              color: reevLegibleText(
                                colors.foregroundSubtle,
                                colors.background,
                                colors.foreground,
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: ReevSpacing.s1),
                    Text(
                      s.value,
                      style: typography.lg.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ],
                ),
              ),
          ],
        );
      },
    );
  }
}

/// Bar chart of one metric by day. Bars grow from the start edge in RTL.
/// Values animate in with baseD; static under reduced motion.
class ReevUsageBarChart extends StatefulWidget {
  const ReevUsageBarChart({
    super.key,
    required this.days,
    this.height = 120,
    this.barLabel,
  });

  final List<ReevUsageDay> days;
  final double height;

  /// Spoken metric name for semantics ("Daily cost").
  final String? barLabel;

  @override
  State<ReevUsageBarChart> createState() => _ReevUsageBarChartState();
}

class _ReevUsageBarChartState extends State<ReevUsageBarChart>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c;

  @override
  void initState() {
    super.initState();
    _c = AnimationController(vsync: this, duration: ReevMotion.baseD);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _c.value = 1;
    } else {
      _c.forward();
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final max = widget.days.fold<double>(
      0,
      (m, d) => d.value > m ? d.value : m,
    );
    final scale = MediaQuery.textScalerOf(context).scale(1);
    return Semantics(
      label: widget.barLabel,
      explicitChildNodes: true,
      // Time axes stay chronological LTR in RTL (design decision).
      child: Directionality(
        textDirection: TextDirection.ltr,
        child: SizedBox(
          height: widget.height + 20 * scale,
          child: AnimatedBuilder(
            animation: _c,
            builder: (context, _) => Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                for (final d in widget.days)
                  Expanded(
                    child: Semantics(
                      container: true,
                      excludeSemantics: true,
                      label: d.valueLabel == null
                          ? d.label
                          : '${d.label}, ${d.valueLabel}',
                      child: Padding(
                        padding: const EdgeInsetsDirectional.symmetric(
                          horizontal: ReevSpacing.s1,
                        ),
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.end,
                          children: [
                            Container(
                              height: max == 0
                                  ? 2
                                  : (widget.height * d.value / max * _c.value)
                                        .clamp(2.0, widget.height),
                              decoration: BoxDecoration(
                                // brand stays strong in light themes; accent is
                                // a pale wash there and bars read as faint.
                                color: colors.brand,
                                borderRadius: BorderRadius.circular(3),
                              ),
                            ),
                            const SizedBox(height: ReevSpacing.s1),
                            Text(
                              d.label,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: typography.x2s.copyWith(
                                color: reevLegibleText(
                                  colors.foregroundSubtlest,
                                  colors.background,
                                  colors.foreground,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Recorder metrics: mono value rows (tokens in/out, cache read/write,
/// wall time). 44 row hit area not needed; rows are read-only.
class ReevRecorderMetrics extends StatelessWidget {
  const ReevRecorderMetrics({super.key, required this.rows});

  final List<ReevUsageStat> rows;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < rows.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Padding(
            padding: const EdgeInsetsDirectional.symmetric(
              vertical: ReevSpacing.s2,
            ),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    rows[i].label,
                    style: typography.base.copyWith(
                      color: reevLegibleText(
                        colors.foregroundSubtle,
                        colors.background,
                        colors.foreground,
                      ),
                    ),
                  ),
                ),
                Text(
                  rows[i].value,
                  textDirection: TextDirection.ltr,
                  style: typography.monoBase,
                ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

/// Whole dashboard with its states: skeleton loading, panda empty, error
/// with retry, offline banner over stale content.
class ReevUsageDashboard extends StatelessWidget {
  const ReevUsageDashboard({
    super.key,
    required this.state,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.offlineLabel,
    required this.sectionLabels,
    this.offline = false,
    this.stats = const [],
    this.days = const [],
    this.metrics = const [],
    this.onRetry,
    this.chartLabel,
  });

  final ReevViewState state;
  final bool offline;
  final List<ReevUsageStat> stats;
  final List<ReevUsageDay> days;
  final List<ReevUsageStat> metrics;
  final String emptyTitle;
  final String errorTitle;
  final String retryLabel;

  /// ReevOfflineBanner text (ScreensL10n.screensOffline).
  final String offlineLabel;
  final VoidCallback? onRetry;
  final String? chartLabel;

  /// (daily section, session-metrics section) headers (ScreensL10n
  /// usageSectionDaily / usageSectionSession).
  final (String, String) sectionLabels;

  @override
  Widget build(BuildContext context) {
    final typography = context.typography;
    final colors = context.colors;
    final content = ListView(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      children: [
        if (offline) ...[
          ReevOfflineBanner(label: offlineLabel),
          const SizedBox(height: ReevSpacing.s4),
        ],
        ReevUsageSummary(stats: stats),
        const SizedBox(height: ReevSpacing.s6),
        Text(
          sectionLabels.$1,
          style: typography.caption.copyWith(
            color: reevLegibleText(
              colors.foregroundSubtle,
              colors.background,
              colors.foreground,
            ),
          ),
        ),
        const SizedBox(height: ReevSpacing.s2),
        ReevUsageBarChart(days: days, barLabel: chartLabel),
        const SizedBox(height: ReevSpacing.s6),
        Text(
          sectionLabels.$2,
          style: typography.caption.copyWith(
            color: reevLegibleText(
              colors.foregroundSubtle,
              colors.background,
              colors.foreground,
            ),
          ),
        ),
        const SizedBox(height: ReevSpacing.s2),
        ReevRecorderMetrics(rows: metrics),
      ],
    );
    return ReevStateView(
      state: state,
      empty: ReevEmptyState(
        icon: Icons.insights_outlined,
        illustration: const ReevPanda(breathing: true),
        title: emptyTitle,
      ),
      error: ReevErrorState(
        title: errorTitle,
        retryLabel: retryLabel,
        onRetry: onRetry,
      ),
      content: content,
    );
  }
}
