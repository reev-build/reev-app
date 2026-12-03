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

/// One automation row: name, subtitle, last-run badge, edit affordance and
/// enable switch; every control has a 44 hit area.
Widget _automationRow(
  BuildContext context,
  ReevAutomation a, {
  required String editLabel,
  required ReevRunLabels runLabels,
  ValueChanged<String>? onToggle,
  ValueChanged<String>? onEdit,
}) {
  final colors = context.colors;
  final typography = context.typography;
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
                onPressed: onEdit == null ? null : () => onEdit(a.id),
              ),
              ReevSwitch(
                value: a.enabled,
                semanticLabel: a.name,
                onChanged: onToggle == null ? null : (_) => onToggle(a.id),
              ),
            ],
          ),
        ],
      ),
    ),
  );
}

/// One run-history row: status badge (never color alone), time, duration
/// and a one-line summary.
Widget _runRow(
  BuildContext context,
  ReevAutomationRun run,
  ReevRunLabels runLabels,
) {
  final colors = context.colors;
  final typography = context.typography;
  return Padding(
    padding: const EdgeInsetsDirectional.symmetric(
      vertical: ReevSpacing.s2,
    ),
    child: Row(
      children: [
        ReevBadge(
          status: _runBadge(run.status, runLabels).$1,
          label: _runBadge(run.status, runLabels).$2,
        ),
        const SizedBox(width: ReevSpacing.s2),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                run.timeLabel,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                textDirection: firstStrongDirection(run.timeLabel),
                style: typography.base,
              ),
              if (run.summary.isNotEmpty)
                Text(
                  run.summary,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  textDirection: firstStrongDirection(run.summary),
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
        if (run.durationLabel.isNotEmpty)
          Text(
            run.durationLabel,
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
  );
}

/// Flat row/divider sequence shared by the lazy variants: the header first,
/// then row at even positions and a 1px divider at odd positions.
Widget _sequenceItem(
  BuildContext context,
  int index,
  List<Widget> header,
  Widget Function(int rowIndex) row,
) {
  if (index < header.length) return header[index];
  final j = index - header.length;
  return j.isEven
      ? row(j ~/ 2)
      : Divider(height: 1, color: context.colors.border);
}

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
    this.scrollable = false,
    this.padding = EdgeInsets.zero,
    this.header = const <Widget>[],
  });

  final List<ReevAutomation> automations;

  /// Tooltip of the edit button (ScreensL10n.automationsEditTooltip).
  final String editLabel;
  final ReevRunLabels runLabels;
  final ValueChanged<String>? onToggle;
  final ValueChanged<String>? onEdit;

  /// When true the list scrolls on its own and builds rows lazily with a
  /// ListView.builder; when false (default) it is a plain Column for
  /// embedding inside an outer scroll view.
  final bool scrollable;

  /// List padding in scrollable mode.
  final EdgeInsetsGeometry padding;

  /// Optional widgets laid out before the rows in scrollable mode.
  final List<Widget> header;

  @override
  Widget build(BuildContext context) {
    Widget row(int i) => _automationRow(
      context,
      automations[i],
      editLabel: editLabel,
      runLabels: runLabels,
      onToggle: onToggle,
      onEdit: onEdit,
    );
    if (!scrollable) {
      return Column(
        children: [
          for (var i = 0; i < automations.length; i++) ...[
            if (i > 0) Divider(height: 1, color: context.colors.border),
            row(i),
          ],
        ],
      );
    }
    final body = automations.isEmpty ? 0 : 2 * automations.length - 1;
    return ListView.builder(
      padding: padding,
      itemCount: header.length + body,
      itemBuilder: (context, index) =>
          _sequenceItem(context, index, header, row),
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
    this.scrollable = false,
    this.padding = EdgeInsets.zero,
    this.header = const <Widget>[],
  });

  final List<ReevAutomationRun> runs;
  final ReevRunLabels runLabels;

  /// When true the list scrolls on its own and builds rows lazily with a
  /// ListView.builder; when false (default) it is a plain Column for
  /// embedding inside an outer scroll view.
  final bool scrollable;

  /// List padding in scrollable mode.
  final EdgeInsetsGeometry padding;

  /// Optional widgets laid out before the rows in scrollable mode.
  final List<Widget> header;

  @override
  Widget build(BuildContext context) {
    Widget row(int i) => _runRow(context, runs[i], runLabels);
    if (!scrollable) {
      return Column(
        children: [
          for (var i = 0; i < runs.length; i++) ...[
            if (i > 0) Divider(height: 1, color: context.colors.border),
            row(i),
          ],
        ],
      );
    }
    final body = runs.isEmpty ? 0 : 2 * runs.length - 1;
    return ListView.builder(
      padding: padding,
      itemCount: header.length + body,
      itemBuilder: (context, index) =>
          _sequenceItem(context, index, header, row),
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
    // One flat lazy list over the whole page: banner, automation rows with
    // dividers, history header, run rows with dividers. The item sequence
    // matches the previous eager composition widget for widget.
    final bannerCount = offline ? 2 : 0;
    final autoBody = automations.isEmpty ? 0 : 2 * automations.length - 1;
    final historyHead = runs.isEmpty ? 0 : 3;
    final runBody = runs.isEmpty ? 0 : 2 * runs.length - 1;
    final total = bannerCount + autoBody + historyHead + runBody;
    final content = ListView.builder(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      itemCount: total,
      itemBuilder: (context, index) {
        var i = index;
        if (i < bannerCount) {
          return i == 0
              ? ReevOfflineBanner(label: offlineLabel)
              : const SizedBox(height: ReevSpacing.s4);
        }
        i -= bannerCount;
        if (i < autoBody) {
          return i.isEven
              ? _automationRow(
                  context,
                  automations[i ~/ 2],
                  editLabel: editLabel,
                  runLabels: runLabels,
                  onToggle: onToggle,
                  onEdit: onEdit,
                )
              : Divider(height: 1, color: colors.border);
        }
        i -= autoBody;
        if (i < historyHead) {
          return switch (i) {
            0 => const SizedBox(height: ReevSpacing.s6),
            1 => Text(
              historyLabel,
              style: typography.caption.copyWith(
                color: reevLegibleText(
                  colors.foregroundSubtle,
                  colors.background,
                  colors.foreground,
                ),
              ),
            ),
            _ => const SizedBox(height: ReevSpacing.s2),
          };
        }
        i -= historyHead;
        return i.isEven
            ? _runRow(context, runs[i ~/ 2], runLabels)
            : Divider(height: 1, color: colors.border);
      },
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
