import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';

/// Goal banner: "Goal  objective  status · #n" under a bottom border.
class ReevGoalBanner extends StatelessWidget {
  const ReevGoalBanner({
    super.key,
    required this.objective,
    required this.status,
    required this.iteration,
  });
  final String objective;
  final String status;
  final int iteration;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final sm = context.typography.sm;
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: 6,
      ),
      decoration: BoxDecoration(
        color: colors.surface,
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(
        children: [
          Text(
            ReevRowStrings.of(context)('chat.goalBanner.label'),
            style: sm.copyWith(color: colors.foregroundSubtle),
          ),
          const SizedBox(width: ReevSpacing.s2),
          Expanded(
            child: Text(
              objective,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: sm.copyWith(color: colors.foreground),
            ),
          ),
          const SizedBox(width: ReevSpacing.s2),
          Container(
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: 6,
              vertical: 2,
            ),
            decoration: BoxDecoration(
              border: Border.all(color: colors.border),
              borderRadius: context.shape.smRadius,
            ),
            child: Text(
              '${ReevRowStrings.of(context).enumLabel('chat.row.goal.$status', status)} · #$iteration',
              style: sm.copyWith(color: colors.foregroundSubtle),
            ),
          ),
        ],
      ),
    );
  }
}

/// Quota banner kinds from sessionQuotaBannerState.
enum ReevQuotaKind {
  modelVeryLow,
  modelExhausted,
  dailyExhausted,
  concurrentLimit,
  providerLimited,
}

class ReevQuotaBanner extends StatelessWidget {
  const ReevQuotaBanner({
    super.key,
    required this.kind,
    this.modelName = '',
    this.remainingPercent,
    this.remainingTokens,
    this.providerLimitedMessage,
    this.onUpgrade,
    this.onDismiss,
  });
  final ReevQuotaKind kind;
  final String modelName;
  final double? remainingPercent;
  final int? remainingTokens;
  final String? providerLimitedMessage;
  final VoidCallback? onUpgrade;

  /// Null = not dismissible.
  final VoidCallback? onDismiss;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final id = switch (kind) {
      ReevQuotaKind.modelVeryLow => 'chat.quota.startPlan.modelVeryLow',
      ReevQuotaKind.modelExhausted => 'chat.quota.startPlan.modelExhausted',
      ReevQuotaKind.dailyExhausted => 'chat.quota.startPlan.dailyExhausted',
      ReevQuotaKind.concurrentLimit => 'chat.quota.startPlan.concurrentLimit',
      ReevQuotaKind.providerLimited => 'chat.quota.providerLimited',
    };
    final msg =
        kind == ReevQuotaKind.providerLimited && providerLimitedMessage != null
        ? providerLimitedMessage!
        : t(id, {
            'model': modelName,
            'remaining': remainingTokens == null
                ? '-'
                : _compact(remainingTokens!),
            'percent': remainingPercent == null
                ? '-'
                : '\u2066${remainingPercent!.clamp(0, 100).round()}%\u2069',
          });
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: ReevSpacing.s2,
      ),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: colors.border),
      ),
      child: LayoutBuilder(
        builder: (context, c) {
          final actions = [
            if (onUpgrade != null)
              ReevButton(
                label: t('chat.quota.action.upgrade'),
                onPressed: onUpgrade,
              ),
            if (onDismiss != null)
              IconButton(
                tooltip: t('chat.quota.close'),
                onPressed: onDismiss,
                icon: Icon(
                  Icons.close,
                  size: 14,
                  color: colors.foregroundSubtle,
                ),
              ),
          ];
          final text = Row(
            children: [
              Icon(Icons.info_outline, size: 16, color: colors.foreground),
              const SizedBox(width: ReevSpacing.s2),
              Expanded(
                child: Text(
                  msg,
                  style: context.typography.base.copyWith(
                    color: colors.foreground,
                  ),
                ),
              ),
            ],
          );
          // Narrow (phone at large text): stack the actions under the message.
          if (c.maxWidth < 360 ||
              MediaQuery.textScalerOf(context).scale(14) > 24) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text,
                if (actions.isNotEmpty)
                  Wrap(
                    crossAxisAlignment: WrapCrossAlignment.center,
                    spacing: ReevSpacing.s2,
                    children: actions,
                  ),
              ],
            );
          }
          return Row(
            children: [
              Expanded(child: text),
              for (final a in actions) ...[
                const SizedBox(width: ReevSpacing.s2),
                a,
              ],
            ],
          );
        },
      ),
    );
  }
}

/// Banner for a startNow input discarded by an agent restart. Offers an
/// explicit resend only when the entry has a replay payload.
class ReevPendingCommandRecoveryBanner extends StatelessWidget {
  const ReevPendingCommandRecoveryBanner({
    super.key,
    this.onResend,
    required this.onDismiss,
  });
  final VoidCallback? onResend;
  final VoidCallback onDismiss;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    return Semantics(
      container: true,
      child: Container(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s3,
          vertical: ReevSpacing.s2,
        ),
        decoration: BoxDecoration(
          color: colors.surface,
          borderRadius: context.shape.xlRadius,
          border: Border.all(color: colors.border),
        ),
        child: Wrap(
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: ReevSpacing.s2,
          children: [
            ConstrainedBox(
              constraints: BoxConstraints(
                maxWidth: MediaQuery.sizeOf(context).width * 0.8,
              ),
              child: Text(
                t('chat.pendingCommand.discarded'),
                style: context.typography.base.copyWith(
                  color: colors.foreground,
                ),
              ),
            ),
            if (onResend != null)
              ReevButton(
                label: t('chat.pendingCommand.resend'),
                onPressed: onResend,
              ),
            TextButton(
              onPressed: onDismiss,
              child: Text(
                t('chat.pendingCommand.dismiss'),
                style: context.typography.base.copyWith(
                  color: colors.foregroundSubtle,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Session opening indicator: one centered bold sentence cycling through
/// phrases every 1.9 s (no skeleton, per the original design decision).
class ReevOpeningIndicator extends StatefulWidget {
  const ReevOpeningIndicator({super.key});
  @override
  State<ReevOpeningIndicator> createState() => _ReevOpeningIndicatorState();
}

class _ReevOpeningIndicatorState extends State<ReevOpeningIndicator> {
  static const _ids = [
    'chat.opening.workingForYou',
    'chat.opening.preparingConversation',
    'chat.opening.almostThere',
    'chat.opening.loadingLatest',
  ];
  int _i = 0;
  Timer? _timer;
  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(milliseconds: 1900), (_) {
      if (mounted) setState(() => _i = (_i + 1) % _ids.length);
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: Center(
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s6,
        ),
        child: Text(
          ReevRowStrings.of(context)(_ids[_i]),
          textAlign: TextAlign.center,
          style: context.typography.lg.copyWith(
            color: context.colors.foregroundSubtle,
            fontWeight: FontWeight.w700,
          ),
        ),
      ),
    ),
  );
}

/// Working row: pulsing dot + label while the control phase is running.
class ReevWorkingRow extends StatelessWidget {
  const ReevWorkingRow({super.key, this.label});
  final String? label;
  @override
  Widget build(BuildContext context) => Row(
    children: [
      const ReevWorkingDot(),
      const SizedBox(width: ReevSpacing.s2),
      Flexible(
        child: Text(
          label ?? ReevRowStrings.of(context)('chat.row.status.running'),
          style: context.typography.base.copyWith(
            color: context.colors.foregroundSubtle,
          ),
        ),
      ),
    ],
  );
}

/// Pending interaction card (permission / user input). The projection keeps
/// these in `pendingInteractions`, not in rows; the dialogs track owns the
/// full UI, this is the timeline-column prompt with its actions.
class ReevPendingInteractionCard extends StatelessWidget {
  const ReevPendingInteractionCard({
    super.key,
    required this.title,
    this.detail,
    this.actions = const [],
  });
  final String title;
  final String? detail;
  final List<Widget> actions;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      width: double.infinity,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      decoration: BoxDecoration(
        color: colors.interactionAskSurface,
        borderRadius: context.shape.xlRadius,
        border: Border.all(
          color: colors.interactionAskForeground.withValues(alpha: 0.25),
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            title,
            style: context.typography.base.copyWith(
              color: colors.interactionAskForeground,
              fontWeight: FontWeight.w700,
            ),
          ),
          if (detail != null)
            Text(
              detail!,
              style: context.typography.base.copyWith(
                color: colors.interactionAskForeground,
              ),
            ),
          if (actions.isNotEmpty)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              child: Wrap(
                spacing: ReevSpacing.s2,
                runSpacing: ReevSpacing.s1,
                children: actions,
              ),
            ),
        ],
      ),
    );
  }
}

/// One row of the status panel's works section.
///
/// Read-only on purpose: the row has no tap target and no cancel control.
/// Our ws client has no `cancelBackgroundWork` command, and the reference
/// hides its Stop button when no cancel handler is wired, so nothing here
/// looks actionable. [workId] is the join key against `workflowRuns`
/// (`workId` ≡ `runId` in the v4 protocol).
class ReevBackgroundWorkItem {
  const ReevBackgroundWorkItem({
    required this.workId,
    required this.title,
    this.kind,
    this.settled,
    this.total,
    this.cancellable = false,
  });
  final String workId;
  final String title;

  /// True only while the work is running and the wire says it can be
  /// cancelled (`cancellable !== false`). A completed work is never
  /// cancellable, so its row never offers Stop.
  final bool cancellable;

  /// `bash` | `agent` | `workflow` when the wire says so (icon hint only).
  final String? kind;

  /// Workflow step counts, when the run projection carries them.
  final int? settled;
  final int? total;
}

/// Status panel: control phase, goal iteration and the turn's file changes
/// (+additions / -deletions, diffAdded/diffRemoved tokens), plus the session's
/// running background works (read-only rows).
class ReevStatusPanel extends StatelessWidget {
  const ReevStatusPanel({
    super.key,
    required this.running,
    this.goalObjective,
    this.goalIteration,
    this.additions,
    this.deletions,
    this.files,
    this.queued = 0,
    this.works = const <ReevBackgroundWorkItem>[],
    this.onCancelWork,
    this.workingSince,
  });
  final bool running;

  /// Anchor for the live working duration. Null shows the label with no
  /// duration, like the reference without `workStatus.durationMs`.
  final DateTime? workingSince;
  final String? goalObjective;
  final int? goalIteration;
  final int? additions;
  final int? deletions;
  final int? files;
  final int queued;

  /// Running background works, already joined to their workflow runs by the
  /// host. Empty hides the section entirely (reference: `works.length === 0
  /// → return null`).
  final List<ReevBackgroundWorkItem> works;

  /// Cancel a running work (v4 `cancelBackgroundWork {workId}`). Null when
  /// the host has no handler, and then no row offers Stop at all - a Stop
  /// with nothing behind it is worse than no Stop.
  final void Function(String workId)? onCancelWork;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final sm = context.typography.sm;
    return Container(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: colors.cardBorder),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: running
                    // Reference live indicator: 3x3 breathing dots, shimmering
                    // label and the duration ticking in tenths.
                    ? ReevWorkingIndicator(
                        label: t('chat.row.status.running'),
                        since: workingSince,
                      )
                    : Text(
                        t('chat.row.status.idle'),
                        style: context.typography.base.copyWith(
                          color: colors.foreground,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
              ),
              if (queued > 0)
                Text(
                  '\u2066+$queued\u2069',
                  style: sm.copyWith(color: colors.foregroundSubtle),
                ),
            ],
          ),
          if (goalObjective != null) ...[
            const SizedBox(height: ReevSpacing.s1),
            Text(
              '${t('chat.goalBanner.label')}: $goalObjective'
              '${goalIteration != null ? ' · ${t('chat.summaryPanel.goalIterationValue', {'count': goalIteration!})}' : ''}',
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
              style: sm.copyWith(color: colors.foregroundSubtle),
            ),
          ],
          if (files != null) ...[
            const SizedBox(height: ReevSpacing.s1),
            Wrap(
              spacing: ReevSpacing.s2,
              children: [
                Text(
                  t('chat.row.status.files', {'files': files!}),
                  style: sm.copyWith(color: colors.foregroundSubtle),
                ),
                if (additions != null)
                  Text(
                    '\u2066+$additions\u2069',
                    style: sm.copyWith(
                      color: colors.diffAddedForeground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                if (deletions != null)
                  Text(
                    '\u2066-$deletions\u2069',
                    style: sm.copyWith(
                      color: colors.diffRemovedForeground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
              ],
            ),
          ],
          if (works.isNotEmpty) ...[
            const SizedBox(height: ReevSpacing.s2),
            Divider(height: 1, color: colors.cardBorder),
            const SizedBox(height: ReevSpacing.s2),
            Semantics(
              container: true,
              header: true,
              child: Text(
                t('chat.backgroundWorks.header', {'count': works.length}),
                key: const Key('status-panel-works-header'),
                style: context.typography.base.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            for (final w in works)
              // Every work row is the same height, whether or not it carries
              // Stop: the trailing slot is always 44x44 and only its contents
              // change. Otherwise a row shrinks the moment its job stops being
              // cancellable and the list reflows under the user's eyes.
              ConstrainedBox(
                key: Key('status-panel-work-${w.workId}'),
                constraints: const BoxConstraints(minHeight: 44),
                child: Padding(
                  padding: const EdgeInsetsDirectional.only(
                    top: ReevSpacing.s1,
                  ),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.center,
                    children: [
                      Padding(
                        padding: const EdgeInsetsDirectional.only(
                          top: 2,
                          end: ReevSpacing.s2,
                        ),
                        child: Icon(
                          w.kind == 'bash'
                              ? Icons.terminal
                              : Icons.account_tree_outlined,
                          size: 16,
                          color: colors.foregroundSubtle,
                        ),
                      ),
                      Expanded(
                        child: Text(
                          w.title,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: sm.copyWith(color: colors.foreground),
                        ),
                      ),
                      if (w.settled != null && w.total != null)
                        Padding(
                          padding: const EdgeInsetsDirectional.only(
                            start: ReevSpacing.s2,
                          ),
                          child: Text(
                            '\u2066${w.settled}/${w.total}\u2069',
                            style: sm.copyWith(color: colors.foregroundSubtle),
                          ),
                        ),
                      // The slot is reserved on every row; it only has contents
                      // when this work can actually be cancelled.
                      SizedBox(
                        width: 44,
                        height: 44,
                        child: !(w.cancellable && onCancelWork != null)
                            ? null
                            : Padding(
                                padding: const EdgeInsetsDirectional.only(
                                  start: ReevSpacing.s1,
                                ),
                                // Visual stays the reference's 24dp-tall text button; the
                                // box gives the thumb a real 44x44 hit area. A 24-tall
                                // target in a dense row is a coin flip, and a Stop you
                                // cannot hit leaves the job running.
                                child: SizedBox(
                                  width: 44,
                                  height: 44,
                                  child: TextButton(
                                    key: Key(
                                      'status-panel-work-stop-${w.workId}',
                                    ),
                                    style: TextButton.styleFrom(
                                      minimumSize: const Size(44, 24),
                                      tapTargetSize:
                                          MaterialTapTargetSize.shrinkWrap,
                                      padding: EdgeInsets.zero,
                                      alignment: Alignment.center,
                                      visualDensity: VisualDensity.compact,
                                    ),
                                    onPressed: () => onCancelWork!(w.workId),
                                    child: Text(
                                      t('chat.statusPanel.runningStop'),
                                      style: sm,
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
        ],
      ),
    );
  }
}

String _compact(int n) {
  if (n >= 1000000) return '${(n / 1000000).toStringAsFixed(1)}M';
  if (n >= 1000) return '${(n / 1000).toStringAsFixed(1)}K';
  return '$n';
}
