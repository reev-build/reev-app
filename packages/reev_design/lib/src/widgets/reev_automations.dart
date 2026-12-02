import 'package:material_ui/material_ui.dart';

import '../tokens/reev_bidi.dart';
import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import 'reev_badge.dart';
import 'reev_feedback.dart';
import 'reev_panda.dart';
import 'reev_states.dart';
import 'reev_switch.dart';

/// Automations: schedule list/edit and run history.
/// Spec: docs/SPEC_AUTOMATIONS.md.

enum ReevRunStatus { success, failed, running, skipped }

/// One scheduled automation.
class ReevAutomation {
  const ReevAutomation({
    required this.id,
    required this.name,
    required this.subtitle,
    this.enabled = true,
    this.lastStatus,
  });
  final String id;
  final String name;

  /// Full localized second line (schedule + next run, joined by the caller
  /// with ScreensL10n.automationsScheduleNext so order and bidi isolation
  /// are right in RTL).
  final String subtitle;
  final bool enabled;
  final ReevRunStatus? lastStatus;
}

/// One past run in the history.
class ReevAutomationRun {
  const ReevAutomationRun({
    required this.status,
    required this.timeLabel,
    this.durationLabel = '',
    this.summary = '',
  });
  final ReevRunStatus status;

  /// When the run happened, localized by the caller.
  final String timeLabel;
  final String durationLabel;
  final String summary;
}

/// Localized badge text for each run status (ScreensL10n
/// automationsRunSuccess/Failed/Running/Skipped).
typedef ReevRunLabels = ({
  String success,
  String failed,
  String running,
  String skipped,
});

(ReevBadgeStatus, String) _runBadge(ReevRunStatus s, ReevRunLabels l) =>
    switch (s) {
      ReevRunStatus.success => (ReevBadgeStatus.success, l.success),
      ReevRunStatus.failed => (ReevBadgeStatus.destructive, l.failed),
      ReevRunStatus.running => (ReevBadgeStatus.progress, l.running),
      ReevRunStatus.skipped => (ReevBadgeStatus.idle, l.skipped),
    };

/// Schedule list: one row per automation with enable switch, last-run
/// badge and an edit affordance; every control has a 44 hit area.
class ReevAutomationList extends StatelessWidget {
  const ReevAutomationList({
    super.key,
    required this.automations,
    required this.editLabel,
    required this.runLabels,
    this.onToggle,
    this.onEdit,
  });

  final List<ReevAutomation> automations;

  /// Tooltip of the edit button (ScreensL10n.automationsEditTooltip).
  final String editLabel;
  final ReevRunLabels runLabels;
  final ValueChanged<String>? onToggle;
  final ValueChanged<String>? onEdit;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < automations.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final a = automations[i];
              return ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Padding(
                  padding: const EdgeInsetsDirectional.symmetric(
                    vertical: ReevSpacing.s2,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      // Name gets the full row width and wraps without a
                      // line cap so long words never ellipsize.
                      Text(
                        a.name,
                        style: typography.base.copyWith(
                          color: a.enabled
                              ? colors.foreground
                              : reevLegibleText(
                                  colors.foregroundSubtle,
                                  colors.background,
                                  colors.foreground,
                                ),
                        ),
                      ),
                      const SizedBox(height: ReevSpacing.s1),
                      // Subtitle gets the full row width too and wraps without
                      // a line cap; badge and controls sit on their own row.
                      Text(
                        a.subtitle,
                        style: typography.xs.copyWith(
                          color: reevLegibleText(
                            colors.foregroundSubtlest,
                            colors.background,
                            colors.foreground,
                          ),
                        ),
                      ),
                      Row(
                        children: [
                          if (a.lastStatus != null)
                            ReevBadge(
                              status: _runBadge(a.lastStatus!, runLabels).$1,
                              label: _runBadge(a.lastStatus!, runLabels).$2,
                            ),
                          const Spacer(),
                          IconButton(
                            tooltip: editLabel,
                            constraints: const BoxConstraints(
                              minWidth: ReevSpacing.minTouchTarget,
                              minHeight: ReevSpacing.minTouchTarget,
                            ),
                            icon: Icon(
                              Icons.edit_outlined,
                              size: 18,
                              color: colors.foregroundSubtle,
                            ),
                            onPressed: onEdit == null
                                ? null
                                : () => onEdit!(a.id),
                          ),
                          ReevSwitch(
                            value: a.enabled,
                            semanticLabel: a.name,
                            onChanged: onToggle == null
                                ? null
                                : (_) => onToggle!(a.id),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              );
            },
          ),
        ],
      ],
    );
  }
}

/// Run history rows: status badge (never color alone), time, duration and a
/// one-line summary.
class ReevAutomationRunHistory extends StatelessWidget {
  const ReevAutomationRunHistory({
    super.key,
    required this.runs,
    required this.runLabels,
  });

  final List<ReevAutomationRun> runs;
  final ReevRunLabels runLabels;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < runs.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Padding(
            padding: const EdgeInsetsDirectional.symmetric(
              vertical: ReevSpacing.s2,
            ),
            child: Row(
              children: [
                ReevBadge(
                  status: _runBadge(runs[i].status, runLabels).$1,
                  label: _runBadge(runs[i].status, runLabels).$2,
                ),
                const SizedBox(width: ReevSpacing.s2),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        runs[i].timeLabel,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        textDirection: firstStrongDirection(runs[i].timeLabel),
                        style: typography.base,
                      ),
                      if (runs[i].summary.isNotEmpty)
                        Text(
                          runs[i].summary,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          textDirection: firstStrongDirection(runs[i].summary),
                          style: typography.xs.copyWith(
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
                if (runs[i].durationLabel.isNotEmpty)
                  Text(
                    runs[i].durationLabel,
                    textDirection: TextDirection.ltr,
                    style: typography.xs.copyWith(
                      color: reevLegibleText(
                        colors.foregroundSubtle,
                        colors.background,
                        colors.foreground,
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

/// Automations screen with its states. Section labels are localized by the
/// caller.
class ReevAutomationsView extends StatelessWidget {
  const ReevAutomationsView({
    super.key,
    required this.state,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.historyLabel,
    required this.offlineLabel,
    required this.editLabel,
    required this.runLabels,
    this.offline = false,
    this.automations = const [],
    this.runs = const [],
    this.onToggle,
    this.onEdit,
    this.onRetry,
  });

  final ReevViewState state;
  final bool offline;
  final List<ReevAutomation> automations;
  final List<ReevAutomationRun> runs;
  final ValueChanged<String>? onToggle;
  final ValueChanged<String>? onEdit;
  final VoidCallback? onRetry;
  final String emptyTitle;
  final String errorTitle;
  final String retryLabel;
  final String historyLabel;

  /// ReevOfflineBanner text (ScreensL10n.screensOffline).
  final String offlineLabel;

  /// Edit tooltip (ScreensL10n.automationsEditTooltip).
  final String editLabel;
  final ReevRunLabels runLabels;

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
        ReevAutomationList(
          automations: automations,
          editLabel: editLabel,
          runLabels: runLabels,
          onToggle: onToggle,
          onEdit: onEdit,
        ),
        if (runs.isNotEmpty) ...[
          const SizedBox(height: ReevSpacing.s6),
          Text(
            historyLabel,
            style: typography.caption.copyWith(
              color: reevLegibleText(
                colors.foregroundSubtle,
                colors.background,
                colors.foreground,
              ),
            ),
          ),
          const SizedBox(height: ReevSpacing.s2),
          ReevAutomationRunHistory(runs: runs, runLabels: runLabels),
        ],
      ],
    );
    return ReevStateView(
      state: state,
      empty: ReevEmptyState(
        icon: Icons.schedule_outlined,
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
