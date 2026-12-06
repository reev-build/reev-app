import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_badge.dart';
import 'reev_button.dart';
import 'reev_controls.dart';
import 'reev_dialog.dart';
import 'reev_feedback.dart';
import 'reev_glass.dart';
import 'reev_motion_widgets.dart';
import 'reev_panda.dart';
import 'reev_states.dart';

/// Subagents page: live runs with context usage, stop / hand off actions, and
/// the context policy (threshold, action, max depth). Design only: the shell
/// maps `state:subagent-runs` / `subagent.progress` to [ReevSubagentRun] and
/// the policy to [ReevSubagentPolicy]; every string and number is formatted
/// by the caller (ScreensL10n, Arabic digits) and arrives ready to show.

/// Lifecycle of one run (mirrors the backend status).
enum ReevRunState { running, stopping, stopped, handedOff, done, failed }

/// What happens when a run crosses the context threshold.
enum ReevContextAction { compact, handoff, off }

class ReevSubagentRun {
  const ReevSubagentRun({
    required this.id,
    required this.name,
    required this.state,
    required this.contextPct,
    required this.tokensLabel,
    this.depth = 0,
    this.costLabel = '',
    this.turnsLabel = '',
    this.updatedLabel = '',
    this.overrideLabel,
    this.thresholdPct,
    this.sessionId = '',
  });
  final String id;

  /// Engine childSessionId. Empty hides the open affordance: a row that
  /// cannot open its chat must not look like it can.
  final String sessionId;
  final String name;
  final ReevRunState state;

  /// Context used, 0..100.
  final int contextPct;

  /// "12.4k / 200k" style, formatted by the caller.
  final String tokensLabel;

  /// Nesting level; indents the card (capped at 3 levels).
  final int depth;
  final String costLabel;
  final String turnsLabel;
  final String updatedLabel;

  /// Shown when this run has its own threshold ("Threshold 60%").
  final String? overrideLabel;

  /// This run's own threshold (display-only in v1). Null = the policy's.
  final int? thresholdPct;
}

class ReevSubagentPolicy {
  const ReevSubagentPolicy({
    this.thresholdPct = defaultThresholdPct,
    this.action = ReevContextAction.compact,
    this.maxDepth = 2,
  });
  static const int defaultThresholdPct = 40;
  static const int minThresholdPct = 10;
  static const int maxThresholdPct = 90;
  static const int minDepth = 1;
  static const int maxDepthLimit = 5;

  final int thresholdPct;
  final ReevContextAction action;
  final int maxDepth;

  ReevSubagentPolicy copyWith({
    int? thresholdPct,
    ReevContextAction? action,
    int? maxDepth,
  }) => ReevSubagentPolicy(
    thresholdPct: thresholdPct ?? this.thresholdPct,
    action: action ?? this.action,
    maxDepth: maxDepth ?? this.maxDepth,
  );
}

/// All user-facing strings (ScreensL10n). No defaults.
class ReevSubagentsLabels {
  const ReevSubagentsLabels({
    required this.activeTitle,
    required this.settingsTitle,
    required this.thresholdTitle,
    required this.thresholdHint,
    required this.actionTitle,
    required this.compactTitle,
    required this.compactBody,
    required this.handoffTitle,
    required this.handoffBody,
    required this.offTitle,
    required this.offBody,
    required this.maxDepthTitle,
    required this.maxDepthHint,
    required this.decreaseLabel,
    required this.increaseLabel,
    required this.stopLabel,
    required this.handoffLabel,
    required this.stopConfirmTitle,
    required this.stopConfirmBody,
    required this.stopConfirmAction,
    required this.stopConfirmCancel,
    required this.contextLabel,
    required this.tokensCaption,
    required this.overThreshold,
    required this.stateRunning,
    required this.stateStopping,
    required this.stateStopped,
    required this.stateHandedOff,
    required this.stateDone,
    required this.stateFailed,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.offlineLabel,
    required this.formatPercent,
    required this.formatNumber,
  });
  final String activeTitle;
  final String settingsTitle;
  final String thresholdTitle;
  final String thresholdHint;
  final String actionTitle;
  final String compactTitle;
  final String compactBody;
  final String handoffTitle;
  final String handoffBody;
  final String offTitle;
  final String offBody;
  final String maxDepthTitle;
  final String maxDepthHint;
  final String decreaseLabel;
  final String increaseLabel;
  final String stopLabel;
  final String handoffLabel;

  /// Stop confirmation dialog. The body gets the run name.
  final String stopConfirmTitle;
  final String Function(String runName) stopConfirmBody;
  final String stopConfirmAction;
  final String stopConfirmCancel;

  /// Semantic name of the meter ("Context used").
  final String contextLabel;
  final String tokensCaption;
  final String overThreshold;
  final String stateRunning;
  final String stateStopping;
  final String stateStopped;
  final String stateHandedOff;
  final String stateDone;
  final String stateFailed;
  final String emptyTitle;
  final String errorTitle;
  final String retryLabel;
  final String offlineLabel;

  /// 40 -> "40%" / "٤٠٪" (locale digits and sign).
  final String Function(int percent) formatPercent;

  /// 3 -> "3" / "٣".
  final String Function(int n) formatNumber;
}

/// Context meter: a bar from the reading-direction start with a threshold
/// tick. The percent is always text beside it; crossing the threshold also
/// swaps the fill to the warning color AND shows a warning label elsewhere,
/// so state never depends on color alone.
class ReevContextMeter extends StatelessWidget {
  const ReevContextMeter({
    super.key,
    required this.percent,
    required this.thresholdPct,
    required this.semanticLabel,
    required this.valueLabel,
  });
  final int percent;
  final int thresholdPct;
  final String semanticLabel;
  final String valueLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final motion = context.motion;
    final over = percent >= thresholdPct;
    final frac = (percent.clamp(0, 100)) / 100;
    final tick = (thresholdPct.clamp(0, 100)) / 100;
    return Semantics(
      label: semanticLabel,
      value: valueLabel,
      child: ExcludeSemantics(
        child: SizedBox(
          height: 10,
          child: LayoutBuilder(
            builder: (context, c) {
              final w = c.maxWidth;
              return Stack(
                children: [
                  PositionedDirectional(
                    start: 0,
                    end: 0,
                    top: 3,
                    height: 4,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        color: colors.border,
                        borderRadius: BorderRadius.circular(2),
                      ),
                    ),
                  ),
                  PositionedDirectional(
                    start: 0,
                    top: 3,
                    height: 4,
                    child: AnimatedContainer(
                      duration: motion.effective(motion.base),
                      width: w * frac,
                      decoration: BoxDecoration(
                        color: over ? colors.warning : colors.brand,
                        borderRadius: BorderRadius.circular(2),
                      ),
                    ),
                  ),
                  PositionedDirectional(
                    start: (w * tick - 1).clamp(0.0, w - 2),
                    top: 0,
                    width: 2,
                    height: 10,
                    child: DecoratedBox(
                      decoration: BoxDecoration(
                        color: colors.foreground,
                        borderRadius: BorderRadius.circular(1),
                      ),
                    ),
                  ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}

(ReevBadgeStatus, String) _stateBadge(ReevRunState s, ReevSubagentsLabels l) =>
    switch (s) {
      ReevRunState.running => (ReevBadgeStatus.progress, l.stateRunning),
      ReevRunState.stopping => (ReevBadgeStatus.warning, l.stateStopping),
      ReevRunState.stopped => (ReevBadgeStatus.idle, l.stateStopped),
      ReevRunState.handedOff => (ReevBadgeStatus.success, l.stateHandedOff),
      ReevRunState.done => (ReevBadgeStatus.success, l.stateDone),
      ReevRunState.failed => (ReevBadgeStatus.destructive, l.stateFailed),
    };

Color _muted(BuildContext context) {
  final c = context.colors;
  return reevLegibleText(c.foregroundSubtle, c.background, c.foreground);
}

class ReevSubagentRunCard extends StatelessWidget {
  const ReevSubagentRunCard({
    super.key,
    required this.run,
    required this.thresholdPct,
    required this.labels,
    this.onStop,
    this.onHandoff,
    this.onOpen,
  });
  final ReevSubagentRun run;
  final int thresholdPct;
  final ReevSubagentsLabels labels;
  final ValueChanged<String>? onStop;
  final ValueChanged<String>? onHandoff;

  /// Tap the card to open the child chat; null when the run has no
  /// childSessionId.
  final VoidCallback? onOpen;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final live = run.state == ReevRunState.running;
    final threshold = run.thresholdPct ?? thresholdPct;
    final over = run.contextPct >= threshold;
    final (badgeStatus, badgeLabel) = _stateBadge(run.state, labels);
    final indent = run.depth.clamp(0, 3) * ReevSpacing.s4;
    final pct = labels.formatPercent(run.contextPct);
    final meta = [
      if (run.turnsLabel.isNotEmpty) run.turnsLabel,
      if (run.costLabel.isNotEmpty) run.costLabel,
      if (run.updatedLabel.isNotEmpty) run.updatedLabel,
    ];
    // One flowing line: tokens · turns · cost · updated. The token count is
    // an isolated LTR run so digits and units never reorder in RTL.
    final mono = type.monoBase.copyWith(
      color: colors.foreground,
      fontSize: type.caption.fontSize,
    );
    final stats = Text.rich(
      TextSpan(
        style: type.caption.copyWith(color: _muted(context)),
        children: [
          TextSpan(text: '${labels.tokensCaption} '),
          TextSpan(text: '\u2066${run.tokensLabel}\u2069', style: mono),
          // The separator hugs the previous item (no-break space), so a
          // wrapped line never starts or ends on a lone dot.
          for (final m in meta) TextSpan(text: '\u00A0· \u2066$m\u2069'),
        ],
      ),
    );
    final actions = live
        ? Wrap(
            spacing: ReevSpacing.s1,
            runSpacing: ReevSpacing.s1,
            children: [
              ReevButton(
                label: labels.handoffLabel,
                variant: ReevButtonVariant.secondary,
                size: ReevButtonSize.compact,
                icon: const Icon(Icons.sync_alt),
                onPressed: onHandoff == null
                    ? null
                    : () {
                        ReevHaptics.fire(ReevHapticKind.medium);
                        onHandoff!(run.id);
                      },
              ),
              ReevButton(
                label: labels.stopLabel,
                variant: ReevButtonVariant.destructive,
                size: ReevButtonSize.compact,
                icon: const Icon(Icons.stop_circle_outlined),
                onPressed: onStop == null
                    ? null
                    : () {
                        ReevHaptics.fire(ReevHapticKind.medium);
                        onStop!(run.id);
                      },
              ),
            ],
          )
        : null;
    final card = ReevFakeGlass(
      borderRadius: context.shape.xlRadius,
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: ReevSpacing.s2,
      ),
      child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Name and state badge share one row; the name wraps.
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(
                  child: Text(
                    run.name,
                    textDirection: firstStrongDirection(run.name),
                    style: type.base.copyWith(
                      color: colors.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                const SizedBox(width: ReevSpacing.s2),
                Semantics(
                  liveRegion: true,
                  child: ReevBadge(status: badgeStatus, label: badgeLabel),
                ),
                // Open affordance: the reference opens the child chat from the
                // row (onOpenSubagentSession). The glyph is named once, as the
                // forward one. This row is not inside a pinned text direction,
                // so Icon mirrors chevron_right on its own in a right-to-left
                // layout; picking chevron_left by direction here was a second
                // flip, and drew an arrow pointing back the way the row came.
                // See packages/reev_l10n/README.md, "Directional glyphs".
                if (onOpen != null) ...[
                  const SizedBox(width: ReevSpacing.s1),
                  Icon(
                    Icons.chevron_right,
                    key: const ValueKey('subagent-open-chevron'),
                    size: 18,
                    color: colors.foregroundSubtle,
                  ),
                ],
              ],
            ),
            if ((over && live) || run.overrideLabel != null) ...[
              const SizedBox(height: ReevSpacing.s1),
              Wrap(
                spacing: ReevSpacing.s2,
                runSpacing: ReevSpacing.s1,
                children: [
                  if (over && live)
                    ReevBadge(
                      status: ReevBadgeStatus.warning,
                      label: labels.overThreshold,
                    ),
                  if (run.overrideLabel != null)
                    ReevBadge(
                      status: ReevBadgeStatus.idle,
                      label: run.overrideLabel!,
                    ),
                ],
              ),
            ],
            const SizedBox(height: ReevSpacing.s1),
            Row(
              children: [
                Directionality(
                  textDirection: TextDirection.ltr,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(minWidth: 44),
                    child: Text(
                      pct,
                      softWrap: false,
                      style: type.monoBase.copyWith(color: colors.foreground),
                    ),
                  ),
                ),
                const SizedBox(width: ReevSpacing.s2),
                Expanded(
                  child: ReevContextMeter(
                    percent: run.contextPct,
                    thresholdPct: threshold,
                    semanticLabel: labels.contextLabel,
                    valueLabel: pct,
                  ),
                ),
              ],
            ),
            const SizedBox(height: ReevSpacing.s1),
            // Stats and actions share a row when it fits, else stack.
            LayoutBuilder(
              builder: (context, c) {
                final scale = MediaQuery.textScalerOf(context).scale(1);
                final inline =
                    actions != null && c.maxWidth >= 420 && scale <= 1.3;
                if (actions == null) return stats;
                if (inline) {
                  return Row(
                    children: [
                      Expanded(child: stats),
                      const SizedBox(width: ReevSpacing.s2),
                      actions,
                    ],
                  );
                }
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    stats,
                    const SizedBox(height: ReevSpacing.s1),
                    actions,
                  ],
                );
              },
            ),
          ],
        ),
    );
    return Padding(
      padding: EdgeInsetsDirectional.only(start: indent),
      child: onOpen == null
          ? card
          : Semantics(
              button: true,
              label: run.name,
              child: InkWell(
                key: const Key('subagent-run-open'),
                borderRadius: context.shape.xlRadius,
                onTap: () {
                  ReevHaptics.fire(ReevHapticKind.selection);
                  onOpen!();
                },
                child: card,
              ),
            ),
    );
  }
}

/// Context policy editor: threshold slider, action choice, max depth.
class ReevSubagentPolicyEditor extends StatelessWidget {
  const ReevSubagentPolicyEditor({
    super.key,
    required this.policy,
    required this.labels,
    this.onChanged,
  });
  final ReevSubagentPolicy policy;
  final ReevSubagentsLabels labels;
  final ValueChanged<ReevSubagentPolicy>? onChanged;

  void _emit(ReevSubagentPolicy p, {bool haptic = true}) {
    if (haptic) ReevHaptics.fire(ReevHapticKind.selection);
    onChanged?.call(p);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final off = policy.action == ReevContextAction.off;
    final muted = _muted(context);
    Widget option(ReevContextAction a, String title, String body) {
      final selected = policy.action == a;
      return Semantics(
        button: true,
        inMutuallyExclusiveGroup: true,
        selected: selected,
        child: InkWell(
          borderRadius: context.shape.lgRadius,
          onTap: onChanged == null
              ? null
              : () => _emit(policy.copyWith(action: a)),
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                vertical: ReevSpacing.s2,
              ),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  ExcludeSemantics(
                    child: IgnorePointer(
                      child: ReevRadio<ReevContextAction>(
                        value: a,
                        groupValue: policy.action,
                        onChanged: (_) {},
                      ),
                    ),
                  ),
                  const SizedBox(width: ReevSpacing.s2),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          title,
                          style: type.base.copyWith(
                            color: colors.foreground,
                            fontWeight: selected
                                ? FontWeight.w600
                                : FontWeight.w400,
                          ),
                        ),
                        Text(body, style: type.sm.copyWith(color: muted)),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
    }

    Widget section(String title, {String? hint, required Widget child}) =>
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              header: true,
              child: Text(
                title,
                style: type.base.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            if (hint != null) Text(hint, style: type.sm.copyWith(color: muted)),
            const SizedBox(height: ReevSpacing.s2),
            child,
          ],
        );

    final pct = labels.formatPercent(policy.thresholdPct);
    return ReevFakeGlass(
      borderRadius: context.shape.xlRadius,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          section(
            labels.actionTitle,
            child: Column(
              children: [
                option(
                  ReevContextAction.compact,
                  labels.compactTitle,
                  labels.compactBody,
                ),
                option(
                  ReevContextAction.handoff,
                  labels.handoffTitle,
                  labels.handoffBody,
                ),
                option(ReevContextAction.off, labels.offTitle, labels.offBody),
              ],
            ),
          ),
          const SizedBox(height: ReevSpacing.s4),
          Opacity(
            opacity: off ? 0.5 : 1,
            child: section(
              labels.thresholdTitle,
              hint: labels.thresholdHint,
              child: Semantics(
                label: labels.thresholdTitle,
                value: pct,
                enabled: !off,
                slider: true,
                increasedValue: labels.formatPercent(
                  (policy.thresholdPct + 5)
                      .clamp(
                        ReevSubagentPolicy.minThresholdPct,
                        ReevSubagentPolicy.maxThresholdPct,
                      )
                      .toInt(),
                ),
                decreasedValue: labels.formatPercent(
                  (policy.thresholdPct - 5)
                      .clamp(
                        ReevSubagentPolicy.minThresholdPct,
                        ReevSubagentPolicy.maxThresholdPct,
                      )
                      .toInt(),
                ),
                onIncrease: off || onChanged == null
                    ? null
                    : () => _emit(
                        policy.copyWith(
                          thresholdPct: (policy.thresholdPct + 5)
                              .clamp(
                                ReevSubagentPolicy.minThresholdPct,
                                ReevSubagentPolicy.maxThresholdPct,
                              )
                              .toInt(),
                        ),
                      ),
                onDecrease: off || onChanged == null
                    ? null
                    : () => _emit(
                        policy.copyWith(
                          thresholdPct: (policy.thresholdPct - 5)
                              .clamp(
                                ReevSubagentPolicy.minThresholdPct,
                                ReevSubagentPolicy.maxThresholdPct,
                              )
                              .toInt(),
                        ),
                      ),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(
                    minHeight: ReevSpacing.minTouchTarget,
                  ),
                  child: Row(
                    children: [
                      Directionality(
                        textDirection: TextDirection.ltr,
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(minWidth: 48),
                          child: Text(
                            pct,
                            textAlign: TextAlign.center,
                            style: type.monoBase.copyWith(
                              color: colors.foreground,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                        ),
                      ),
                      Expanded(
                        child: SliderTheme(
                          data: SliderThemeData(
                            trackHeight: 4,
                            activeTrackColor: colors.brand,
                            inactiveTrackColor: colors.border,
                            thumbColor: colors.brand,
                            overlayColor: colors.brand.withValues(alpha: 0.16),
                            activeTickMarkColor: colors.primaryForeground,
                            inactiveTickMarkColor: colors.foregroundSubtle,
                          ),
                          child: ExcludeSemantics(
                            child: Slider(
                              min: ReevSubagentPolicy.minThresholdPct
                                  .toDouble(),
                              max: ReevSubagentPolicy.maxThresholdPct
                                  .toDouble(),
                              divisions:
                                  (ReevSubagentPolicy.maxThresholdPct -
                                      ReevSubagentPolicy.minThresholdPct) ~/
                                  5,
                              value: policy.thresholdPct
                                  .clamp(
                                    ReevSubagentPolicy.minThresholdPct,
                                    ReevSubagentPolicy.maxThresholdPct,
                                  )
                                  .toDouble(),
                              onChanged: off || onChanged == null
                                  ? null
                                  : (v) => _emit(
                                      policy.copyWith(thresholdPct: v.round()),
                                    ),
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          const SizedBox(height: ReevSpacing.s4),
          section(
            labels.maxDepthTitle,
            hint: labels.maxDepthHint,
            child: Semantics(
              container: true,
              explicitChildNodes: true,
              child: Row(
                children: [
                  Semantics(
                    label: labels.decreaseLabel,
                    button: true,
                    child: IconButton(
                      tooltip: labels.decreaseLabel,
                      constraints: const BoxConstraints(
                        minWidth: ReevSpacing.minTouchTarget,
                        minHeight: ReevSpacing.minTouchTarget,
                      ),
                      icon: const Icon(Icons.remove),
                      onPressed:
                          onChanged == null ||
                              policy.maxDepth <= ReevSubagentPolicy.minDepth
                          ? null
                          : () => _emit(
                              policy.copyWith(maxDepth: policy.maxDepth - 1),
                            ),
                    ),
                  ),
                  ConstrainedBox(
                    constraints: const BoxConstraints(minWidth: 40),
                    child: Semantics(
                      label: labels.maxDepthTitle,
                      value: labels.formatNumber(policy.maxDepth),
                      liveRegion: true,
                      excludeSemantics: true,
                      child: Text(
                        labels.formatNumber(policy.maxDepth),
                        textAlign: TextAlign.center,
                        style: type.monoBase.copyWith(
                          color: colors.foreground,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ),
                  Semantics(
                    label: labels.increaseLabel,
                    button: true,
                    child: IconButton(
                      tooltip: labels.increaseLabel,
                      constraints: const BoxConstraints(
                        minWidth: ReevSpacing.minTouchTarget,
                        minHeight: ReevSpacing.minTouchTarget,
                      ),
                      icon: const Icon(Icons.add),
                      onPressed:
                          onChanged == null ||
                              policy.maxDepth >=
                                  ReevSubagentPolicy.maxDepthLimit
                          ? null
                          : () => _emit(
                              policy.copyWith(maxDepth: policy.maxDepth + 1),
                            ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// The page: active runs (with the four view states) above the policy.
class ReevSubagentsPage extends StatelessWidget {
  const ReevSubagentsPage({
    super.key,
    required this.state,
    required this.labels,
    required this.policy,
    this.runs = const [],
    this.offline = false,
    this.confirmStop = true,
    this.onStop,
    this.onHandoff,
    this.onOpen,
    this.onPolicyChanged,
    this.onRetry,
  });
  final ReevViewState state;
  final ReevSubagentsLabels labels;
  final ReevSubagentPolicy policy;
  final List<ReevSubagentRun> runs;
  final bool offline;

  /// Stop is hard to undo: ask first (destructive confirm, focus on Cancel).
  final bool confirmStop;
  final ValueChanged<String>? onStop;
  final ValueChanged<String>? onHandoff;

  /// Opens a run's child chat (reference `onOpenSubagentSession`): the engine
  /// childSessionId of the run whose row was tapped.
  final ValueChanged<String>? onOpen;
  final ValueChanged<ReevSubagentPolicy>? onPolicyChanged;
  final VoidCallback? onRetry;

  Future<void> _stop(BuildContext context, ReevSubagentRun r) async {
    if (confirmStop) {
      final ok = await showReevConfirm(
        context: context,
        title: labels.stopConfirmTitle,
        message: labels.stopConfirmBody(r.name),
        confirmLabel: labels.stopConfirmAction,
        cancelLabel: labels.stopConfirmCancel,
        destructive: true,
      );
      if (ok != true) return;
    }
    onStop?.call(r.id);
  }

  @override
  Widget build(BuildContext context) {
    final type = context.typography;
    final colors = context.colors;
    Widget header(String t) => Padding(
      padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
      child: Semantics(
        header: true,
        child: Text(t, style: type.caption.copyWith(color: _muted(context))),
      ),
    );
    final list = ReevStateView(
      state: state,
      loading: const ReevSkeletonRows(),
      empty: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          vertical: ReevSpacing.s6,
        ),
        child: ReevEmptyState(
          icon: Icons.account_tree_outlined,
          illustration: const ReevPanda(breathing: true),
          title: labels.emptyTitle,
        ),
      ),
      error: ReevErrorState(
        title: labels.errorTitle,
        retryLabel: labels.retryLabel,
        onRetry: onRetry,
      ),
      // The runs are rendered as a sliver below, not through this view: a
      // Column of cards inside a plain ListView built every run card on every
      // build, and this page is meant to carry many parallel sub-agents.
      content: const SizedBox.shrink(),
    );
    Widget runCard(ReevSubagentRun r) => ReevSubagentRunCard(
          run: r,
          thresholdPct: policy.thresholdPct,
          labels: labels,
          onStop: onStop == null ? null : (id) => _stop(context, r),
          onHandoff: onHandoff,
          onOpen: onOpen == null || r.sessionId.isEmpty
              ? null
              : () => onOpen!(r.sessionId),
        );
    return ColoredBox(
      color: colors.background,
      child: CustomScrollView(
        slivers: [
          SliverPadding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
            sliver: SliverMainAxisGroup(
              slivers: [
                if (offline)
                  SliverToBoxAdapter(
                    child: Column(
                      children: [
                        ReevOfflineBanner(label: labels.offlineLabel),
                        const SizedBox(height: ReevSpacing.s4),
                      ],
                    ),
                  ),
                SliverToBoxAdapter(child: header(labels.activeTitle)),
                if (state == ReevViewState.content)
                  SliverList.builder(
                    itemCount: runs.length,
                    itemBuilder: (context, i) => Padding(
                      padding: const EdgeInsetsDirectional.only(
                        bottom: ReevSpacing.s2,
                      ),
                      child: runCard(runs[i]),
                    ),
                  )
                else
                  SliverToBoxAdapter(child: list),
                SliverToBoxAdapter(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      const SizedBox(height: ReevSpacing.s5),
                      header(labels.settingsTitle),
                      ReevSubagentPolicyEditor(
                        policy: policy,
                        labels: labels,
                        onChanged: onPolicyChanged,
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
