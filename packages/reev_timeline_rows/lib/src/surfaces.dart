import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';

/// Goal banner: "Goal  objective  status · #n" under a bottom border.
class ReevGoalBanner extends StatelessWidget {
  const ReevGoalBanner({super.key, required this.objective, required this.status, required this.iteration});
  final String objective;
  final String status;
  final int iteration;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final sm = context.typography.sm;
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s3, vertical: 6),
      decoration: BoxDecoration(
        color: colors.surface,
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Row(children: [
        Text(ReevRowStrings.of(context)('chat.goalBanner.label'), style: sm.copyWith(color: colors.foregroundSubtle)),
        const SizedBox(width: ReevSpacing.s2),
        Expanded(
          child: Text(objective, maxLines: 2, overflow: TextOverflow.ellipsis, style: sm.copyWith(color: colors.foreground)),
        ),
        const SizedBox(width: ReevSpacing.s2),
        Container(
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 6, vertical: 2),
          decoration: BoxDecoration(
            border: Border.all(color: colors.border),
            borderRadius: context.shape.smRadius,
          ),
          child: Text('${ReevRowStrings.of(context).enumLabel('chat.row.goal.$status', status)} · #$iteration', style: sm.copyWith(color: colors.foregroundSubtle)),
        ),
      ]),
    );
  }
}

/// Quota banner kinds from sessionQuotaBannerState.
enum ReevQuotaKind { modelVeryLow, modelExhausted, dailyExhausted, concurrentLimit, providerLimited }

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
    final msg = kind == ReevQuotaKind.providerLimited && providerLimitedMessage != null
        ? providerLimitedMessage!
        : t(id, {
            'model': modelName,
            'remaining': remainingTokens == null ? '-' : _compact(remainingTokens!),
            'percent': remainingPercent == null ? '-' : '\u2066${remainingPercent!.clamp(0, 100).round()}%\u2069',
          });
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s3, vertical: ReevSpacing.s2),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: colors.border),
      ),
      child: LayoutBuilder(builder: (context, c) {
        final actions = [
          if (onUpgrade != null)
            ReevButton(label: t('chat.quota.action.upgrade'), onPressed: onUpgrade),
          if (onDismiss != null)
            IconButton(
              tooltip: t('chat.quota.close'),
              onPressed: onDismiss,
              icon: Icon(Icons.close, size: 14, color: colors.foregroundSubtle),
            ),
        ];
        final text = Row(children: [
          Icon(Icons.info_outline, size: 16, color: colors.foreground),
          const SizedBox(width: ReevSpacing.s2),
          Expanded(child: Text(msg, style: context.typography.base.copyWith(color: colors.foreground))),
        ]);
        // Narrow (phone at large text): stack the actions under the message.
        if (c.maxWidth < 360 || MediaQuery.textScalerOf(context).scale(14) > 24) {
          return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            text,
            if (actions.isNotEmpty)
              Wrap(
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: ReevSpacing.s2,
                children: actions,
              ),
          ]);
        }
        return Row(children: [
          Expanded(child: text),
          for (final a in actions) ...[const SizedBox(width: ReevSpacing.s2), a],
        ]);
      }),
    );
  }
}

/// Banner for a startNow input discarded by an agent restart. Offers an
/// explicit resend only when the entry has a replay payload.
class ReevPendingCommandRecoveryBanner extends StatelessWidget {
  const ReevPendingCommandRecoveryBanner({super.key, this.onResend, required this.onDismiss});
  final VoidCallback? onResend;
  final VoidCallback onDismiss;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    return Semantics(
      container: true,
      child: Container(
        padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s3, vertical: ReevSpacing.s2),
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
              constraints: BoxConstraints(maxWidth: MediaQuery.sizeOf(context).width * 0.8),
              child: Text(t('chat.pendingCommand.discarded'),
                  style: context.typography.base.copyWith(color: colors.foreground)),
            ),
            if (onResend != null)
              ReevButton(label: t('chat.pendingCommand.resend'), onPressed: onResend),
            TextButton(
              onPressed: onDismiss,
              child: Text(t('chat.pendingCommand.dismiss'),
                  style: context.typography.base.copyWith(color: colors.foregroundSubtle)),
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
            padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s6),
            child: Text(
              ReevRowStrings.of(context)(_ids[_i]),
              textAlign: TextAlign.center,
              style: context.typography.lg.copyWith(color: context.colors.foregroundSubtle, fontWeight: FontWeight.w700),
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
  Widget build(BuildContext context) => Row(children: [
        const ReevWorkingDot(),
        const SizedBox(width: ReevSpacing.s2),
        Flexible(
          child: Text(label ?? ReevRowStrings.of(context)('chat.row.status.running'),
              style: context.typography.base.copyWith(color: context.colors.foregroundSubtle)),
        ),
      ]);
}

/// Pending interaction card (permission / user input). The projection keeps
/// these in `pendingInteractions`, not in rows; the dialogs track owns the
/// full UI, this is the timeline-column prompt with its actions.
class ReevPendingInteractionCard extends StatelessWidget {
  const ReevPendingInteractionCard({super.key, required this.title, this.detail, this.actions = const []});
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
        border: Border.all(color: colors.interactionAskForeground.withValues(alpha: 0.25)),
      ),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(title,
            style: context.typography.base.copyWith(color: colors.interactionAskForeground, fontWeight: FontWeight.w700)),
        if (detail != null) Text(detail!, style: context.typography.base.copyWith(color: colors.interactionAskForeground)),
        if (actions.isNotEmpty)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
            child: Wrap(spacing: ReevSpacing.s2, runSpacing: ReevSpacing.s1, children: actions),
          ),
      ]),
    );
  }
}

/// Status panel: control phase, goal iteration and the turn's file changes
/// (+additions / -deletions, diffAdded/diffRemoved tokens).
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
  });
  final bool running;
  final String? goalObjective;
  final int? goalIteration;
  final int? additions;
  final int? deletions;
  final int? files;
  final int queued;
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
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          if (running) ...[const ReevWorkingDot(), const SizedBox(width: ReevSpacing.s2)],
          Expanded(
            child: Text(t(running ? 'chat.row.status.running' : 'chat.row.status.idle'),
                style: context.typography.base.copyWith(color: colors.foreground, fontWeight: FontWeight.w600)),
          ),
          if (queued > 0) Text('\u2066+$queued\u2069', style: sm.copyWith(color: colors.foregroundSubtle)),
        ]),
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
          Wrap(spacing: ReevSpacing.s2, children: [
            Text(t('chat.row.status.files', {'files': files!}), style: sm.copyWith(color: colors.foregroundSubtle)),
            if (additions != null)
              Text('\u2066+$additions\u2069', style: sm.copyWith(color: colors.diffAddedForeground, fontWeight: FontWeight.w600)),
            if (deletions != null)
              Text('\u2066-$deletions\u2069', style: sm.copyWith(color: colors.diffRemovedForeground, fontWeight: FontWeight.w600)),
          ]),
        ],
      ]),
    );
  }
}

String _compact(int n) {
  if (n >= 1000000) return '${(n / 1000000).toStringAsFixed(1)}M';
  if (n >= 1000) return '${(n / 1000).toStringAsFixed(1)}K';
  return '$n';
}
