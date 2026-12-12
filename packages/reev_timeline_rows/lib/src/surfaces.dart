import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'plan_directory.dart';
import 'row_clock.dart';
import 'status_display_mode.dart';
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
/// The row has no tap target, but it does carry Stop: the panel draws one per
/// cancellable work whenever it has an `onCancelWork` handler, and that handler
/// is the app's `cancelBackgroundWork {workId}` over the ws transport
/// (app/lib/screens/state_session_controller.dart:629-647). The reference
/// hides its Stop button when no cancel handler is wired, and so do we - the
/// row keeps its height either way. [workId] is the join key against
/// `workflowRuns` (`workId` ≡ `runId` in the v4 protocol).
class ReevBackgroundWorkItem {
  const ReevBackgroundWorkItem({
    required this.workId,
    required this.title,
    this.kind,
    this.settled,
    this.total,
    this.cancellable = false,
    this.startedAt,
  });
  final String workId;
  final String title;

  /// The wire's `startedAt` for this work. Null hides the elapsed label; it is
  /// never filled from a local clock.
  final DateTime? startedAt;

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

/// One running workflow run (reference `ConversationStatusPanelWorkflowRun`).
/// A row exists for every live run the projection carries, joined or not; the
/// Stop control appears only when the run is backed by a cancellable work.
class ReevWorkflowRunItem {
  const ReevWorkflowRunItem(
    this.runId,
    this.title, {
    this.status,
    this.settled,
    this.total,
    this.workId,
    this.cancellable = false,
  });
  final String runId;

  /// Display name. Equal to [runId] means the run has no name of its own; the
  /// section then shows the translated fallback instead of an engine id.
  final String title;

  /// `pending` | `running` when a run backs the row. Null on a degraded row
  /// (a workflow work with no run), which says nothing about its state.
  final String? status;
  final int? settled;
  final int? total;

  /// Cancel handle: the work's id, present only while that work is running.
  final String? workId;
  final bool cancellable;
}

/// One live child session (reference `ConversationStatusPanelRunningSubagent`).
class ReevRunningAgentItem {
  const ReevRunningAgentItem(
    this.childSessionId,
    this.title, {
    this.startedAt,
    this.workId,
    this.cancellable = false,
  });
  final String childSessionId;
  final String title;

  /// When the child started, for the elapsed label. Null hides the label
  /// rather than showing a zero it cannot vouch for.
  final DateTime? startedAt;

  /// Cancel handle for the child's background work, when the wire carries one.
  final String? workId;
  final bool cancellable;
}

/// One plan/todo step (reference `PlanState.items`). The engine's own status
/// words are mapped by the host; nothing here infers progress.
enum ReevPlanStatus { pending, inProgress, completed }

class ReevPlanItem {
  const ReevPlanItem(this.id, this.title, this.status);
  final String id;
  final String title;
  final ReevPlanStatus status;
}

/// The reference's todo window (ConversationStatusPanel
/// `getStatusPanelTodoFocusWindow`): above six items the section keeps a
/// three-row window around the step that is running (or the first unfinished
/// one, or the tail when everything is done) and folds the rest.
class ReevPlanWindow {
  const ReevPlanWindow({
    required this.compact,
    required this.preceding,
    required this.focus,
    required this.following,
  });
  final bool compact;
  final List<ReevPlanItem> preceding, focus, following;
}

const int kPlanCompactThreshold = 6;
const int kPlanFocusWindowSize = 3;

ReevPlanWindow planWindow(List<ReevPlanItem> items) {
  if (items.length <= kPlanCompactThreshold) {
    return ReevPlanWindow(
        compact: false, preceding: const [], focus: items, following: const []);
  }
  final running = items.indexWhere((i) => i.status == ReevPlanStatus.inProgress);
  final firstUnfinished =
      items.indexWhere((i) => i.status != ReevPlanStatus.completed);
  final focusIndex = running >= 0
      ? running
      : firstUnfinished >= 0
          ? firstUnfinished
          : (items.length - kPlanFocusWindowSize).clamp(0, items.length);
  // Back-fill so the window keeps three rows near the end of the list too.
  final start = focusIndex.clamp(0, items.length - kPlanFocusWindowSize);
  final end = (start + kPlanFocusWindowSize).clamp(0, items.length);
  return ReevPlanWindow(
    compact: true,
    preceding: items.sublist(0, start),
    focus: items.sublist(start, end),
    following: items.sublist(end),
  );
}

/// Status panel "Progress" section: the plan the agent is working through.
/// Title + done/total, then one row per step (check / arrow / circle), with
/// the reference's three-row focus window and fold rows above six steps.
class ReevStatusPlanSection extends StatefulWidget {
  const ReevStatusPlanSection({super.key, required this.items});
  final List<ReevPlanItem> items;
  @override
  State<ReevStatusPlanSection> createState() => _ReevStatusPlanSectionState();
}

class _ReevStatusPlanSectionState extends State<ReevStatusPlanSection> {
  bool _earlierOpen = false;
  bool _laterOpen = false;

  @override
  Widget build(BuildContext context) {
    final items = widget.items;
    if (items.isEmpty) return const SizedBox.shrink();
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final sm = context.typography.sm;
    final done = items.where((i) => i.status == ReevPlanStatus.completed).length;
    final allDone = done >= items.length;
    final w = planWindow(items);
    return Semantics(
      container: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            height: 32,
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    t.call('chat.statusPanel.todo'),
                    key: const Key('status-plan-header'),
                    style: context.typography.base.copyWith(
                      color: colors.foregroundSubtle,
                    ),
                  ),
                ),
                Text(
                  '\u2066$done/${items.length}\u2069',
                  key: const Key('status-plan-count'),
                  style: sm.copyWith(
                    color: allDone ? colors.success : colors.foregroundSubtle,
                  ),
                ),
              ],
            ),
          ),
          ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 320),
            child: SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (w.compact && w.preceding.isNotEmpty)
                    _foldRow(
                      key: const Key('status-plan-earlier'),
                      label: t.call('chat.statusPanel.todoEarlierFold',
                          {'count': w.preceding.length}),
                      open: _earlierOpen,
                      onTap: () => setState(() => _earlierOpen = !_earlierOpen),
                      items: _earlierOpen ? w.preceding : const [],
                    ),
                  for (final i in w.focus) _planRow(context, i),
                  if (w.compact && w.following.isNotEmpty)
                    _foldRow(
                      key: const Key('status-plan-later'),
                      label: t.call('chat.statusPanel.todoLaterFold',
                          {'count': w.following.length}),
                      open: _laterOpen,
                      onTap: () => setState(() => _laterOpen = !_laterOpen),
                      items: _laterOpen ? w.following : const [],
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  /// Fold row: the reference opens a hover card on desktop; on a phone the
  /// tap expands the same rows in place, which keeps the whole plan reachable
  /// without a floating layer over the conversation.
  Widget _foldRow({
    required Key key,
    required String label,
    required bool open,
    required VoidCallback onTap,
    required List<ReevPlanItem> items,
  }) {
    final colors = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          button: true,
          expanded: open,
          child: InkWell(
            key: key,
            onTap: onTap,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 32),
              child: Row(
                children: [
                  // The reference's todo preview trigger (TodoPreviewTrigger,
                  // ConversationStatusPanel.tsx:703-725 at v3.18.2 (fec9759),
                  // the last version that carried it; gone at 82a618d4) uses a
                  // fixed
                  // ChevronLeftIcon; Icons.chevron_left carries
                  // matchTextDirection, so the framework mirrors it in RTL
                  // by itself. A Transform.flip here would cancel that
                  // mirror and render English direction in Arabic.
                  Icon(
                    open ? Icons.keyboard_arrow_down : Icons.chevron_left,
                    size: 14,
                    color: colors.foregroundSubtle,
                  ),
                  const SizedBox(width: ReevSpacing.s2),
                  Expanded(
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.typography.base
                          .copyWith(color: colors.foregroundSubtle),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
        for (final i in items) _planRow(context, i),
      ],
    );
  }

  Widget _planRow(BuildContext context, ReevPlanItem item) {
    final colors = context.colors;
    final done = item.status == ReevPlanStatus.completed;
    final running = item.status == ReevPlanStatus.inProgress;
    return ConstrainedBox(
      key: Key('status-plan-${item.id}'),
      constraints: const BoxConstraints(minHeight: 32),
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s2, vertical: 6),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.only(top: 2),
              child: Icon(
                done
                    ? Icons.check_circle
                    : running
                        ? Icons.arrow_right_alt
                        : Icons.circle_outlined,
                size: 14,
                color: done
                    ? colors.success
                    : running
                        ? colors.foreground
                        : colors.foregroundSubtlest,
              ),
            ),
            const SizedBox(width: ReevSpacing.s2),
            Expanded(
              child: Text(
                item.title,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: context.typography.base.copyWith(
                  height: 20 / 14,
                  color: done ? colors.foregroundSubtlest : colors.foreground,
                  decoration: done ? TextDecoration.lineThrough : null,
                  decorationColor: colors.foregroundSubtlest,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Reference ChatViewSummaryPanelVariant. Under `auto` the panel is a capsule
/// below 1280cqw and a card above it, which on a phone means it starts
/// collapsed (ConversationStatusPanel.tsx:1992-2005 @82a618d4).
///
/// `expanded` and `collapsed` are the reader's override. They choose how the
/// panel OPENS, not what it may do: under `collapsed` the capsule still expands
/// when tapped. A mode that seals the panel would be a setting that disables a
/// control, and the reference's variant is a display variant, not a lock.
enum ReevStatusDisplayMode {
  auto,
  expanded,
  collapsed;

  /// Whether the panel opens as the card (true) or the capsule (false).
  ///
  /// `auto` opens as the capsule here because this widget has no width query
  /// of its own; the shell decides the variant, and on the phone widths the app
  /// targets that is the capsule.
  bool get startsExpanded => this == ReevStatusDisplayMode.expanded;
}

/// The capsule's one line, in the priority order the reference used at v3.18.2
/// (fec9759, ConversationStatusPanel.tsx:1826-1900, `summaryMetric`; the chain
/// is gone at 82a618d4): the live workflow, the step being worked on, an active
/// goal, git changes, a verified goal, the last finished step, the done/total
/// count, the latest saved plan, a running count, and finally ended workflows.
///
/// Null when nothing is worth saying, and then nothing is drawn at all, which
/// is what v3.18.2 did at :1906 (`if (!summaryMetric) return null`).
Widget? buildReevStatusMetric(
  BuildContext context, {
  String? goalObjective,
  String? goalStatus,
  int? additions,
  int? deletions,
  List<ReevPlanItem> plan = const <ReevPlanItem>[],
  List<ReevBackgroundWorkItem> works = const <ReevBackgroundWorkItem>[],
  int runningBash = 0,
  int runningSubagent = 0,
  String? sessionPlanTitle,
  int endedWorkflows = 0,
}) {
  final colors = context.colors;
  final t = ReevRowStrings.of(context);
  final sm = context.typography.base;

  Widget metric(
    IconData icon,
    Color color,
    String text, {
    List<Widget> trailing = const <Widget>[],
    Key? textKey = const Key('status-capsule-text'),
  }) =>
      Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 16, color: color),
          const SizedBox(width: ReevSpacing.s2),
          Flexible(
            child: Text(
              text,
              key: textKey,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: sm.copyWith(color: colors.foreground),
            ),
          ),
          ...trailing,
        ],
      );

  Widget count(String value, {Color? color}) => Padding(
        padding: const EdgeInsetsDirectional.only(start: ReevSpacing.s2),
        child: Text('\u2066$value\u2069',
            style: sm.copyWith(color: color ?? colors.foregroundSubtle)),
      );

  // 1. A live workflow run outranks everything: while it runs, it is what the
  // session is doing, and the main agent's own turn is usually long over.
  final liveWorkflows = [
    for (final w in works)
      if (w.kind == 'workflow') w
  ];
  if (liveWorkflows.isNotEmpty) {
    final first = liveWorkflows.first;
    return metric(Icons.account_tree_outlined, colors.foreground, first.title,
        trailing: [
          if (first.settled != null && first.total != null)
            count('${first.settled}/${first.total}')
          else if (liveWorkflows.length > 1)
            count('+${liveWorkflows.length - 1}'),
        ]);
  }

  // 2. The step being worked on, else the first one still to do.
  ReevPlanItem? current;
  for (final i in plan) {
    if (i.status == ReevPlanStatus.inProgress) {
      current = i;
      break;
    }
  }
  current ??= plan.isEmpty
      ? null
      : plan.firstWhere((i) => i.status == ReevPlanStatus.pending,
          orElse: () => const ReevPlanItem('', '', ReevPlanStatus.pending));
  if (current != null && current.id.isEmpty) current = null;
  if (current != null) {
    return metric(Icons.arrow_right_alt, colors.foreground, current.title);
  }

  final title = goalObjective;
  // A goal the verifier has not accepted is still open (reference
  // `isActiveGoal`: active | notSatisfied | paused | verifying). An unknown
  // status is treated as open, which is what the panel did before it could
  // read one.
  final activeGoal = goalStatus == null ||
      const {'active', 'notSatisfied', 'paused', 'verifying'}
          .contains(goalStatus);

  // 3. An open goal.
  if (title != null && activeGoal) {
    return metric(Icons.flag_outlined, colors.foreground, title);
  }

  // 4. Git changes, with the diff colours the reference uses for each side.
  final added = additions ?? 0;
  final removed = deletions ?? 0;
  if (added + removed > 0) {
    return metric(Icons.difference_outlined, colors.foreground,
        t.call('chat.statusPanel.changes'),
        trailing: [
          if (added > 0) count('+$added', color: colors.diffAddedForeground),
          if (removed > 0)
            Padding(
              padding: const EdgeInsetsDirectional.only(start: ReevSpacing.s1),
              child: Text('\u2066-$removed\u2069',
                  style: sm.copyWith(color: colors.diffRemovedForeground)),
            ),
        ]);
  }

  // 5. A goal the verifier accepted.
  if (title != null && goalStatus == 'verified') {
    return metric(Icons.flag_outlined, colors.foreground, title);
  }

  // 6. The last step that finished.
  final done = [
    for (final i in plan)
      if (i.status == ReevPlanStatus.completed) i
  ];
  if (done.isNotEmpty) {
    return metric(Icons.check_circle, colors.success, done.last.title);
  }

  // 7. Plain progress.
  if (plan.isNotEmpty) {
    final n = plan.where((i) => i.status == ReevPlanStatus.completed).length;
    return metric(Icons.checklist, colors.foregroundSubtle,
        t.call('chat.statusPanel.todo'),
        trailing: [count('$n/${plan.length}')]);
  }

  // 8. The latest saved plan for the session.
  if (sessionPlanTitle != null && sessionPlanTitle.trim().isNotEmpty) {
    return metric(Icons.checklist, colors.foreground, sessionPlanTitle.trim());
  }

  // 9. A running count, as a fallback: the reference is explicit that live
  // counts must not compete with a goal, plan or git state above them.
  final runningCount = runningBash + runningSubagent;
  // Without explicit counts, the works list itself is the count: that is what
  // the panel showed before it could read live terminal and agent counts.
  if (runningCount == 0 && works.isNotEmpty) {
    return metric(Icons.terminal, colors.foreground,
        t.call('chat.backgroundWorks.header', {'count': works.length}));
  }
  if (runningCount > 0) {
    final mixed = runningBash > 0 && runningSubagent > 0;
    return metric(
      mixed
          ? Icons.bolt
          : runningSubagent > 0
              ? Icons.smart_toy_outlined
              : Icons.terminal,
      colors.foreground,
      runningSubagent > 0
          ? t.call('chat.statusPanel.runningAgentsValue', {
              'count': '$runningCount',
            })
          : t.call('chat.summaryPanel.runningBackgroundTasksMiniValue', {
              'count': '$runningCount',
            }),
    );
  }

  // 10. Ended workflows keep the shell alive after a restart, when nothing is
  // live but the run directory is still worth opening.
  if (endedWorkflows > 0) {
    return metric(Icons.account_tree_outlined, colors.foregroundSubtle,
        t.call('chat.statusPanel.endedWorkflows'),
        trailing: [count('$endedWorkflows')]);
  }
  return null;
}

/// The collapsed panel: one line inside a rounded shell, 34px tall and never
/// wrapping by design. The reference's popover clamp does not apply here - we
/// are not in a popover.
/// The status panel's Plans section: a directory of the plans this session
/// produced, newest first. Each row opens the plan detail tab - the same tab
/// the plan card opens - so this is a way back to a plan, not a second viewer.
///
/// Reference: SessionPlansStatusSection (ConversationStatusPanel.tsx:814-860 @82a618d4).
class ReevStatusSessionPlansSection extends StatelessWidget {
  const ReevStatusSessionPlansSection({
    super.key,
    required this.items,
    this.onOpen,
  });

  final List<ReevSessionPlanItem> items;

  /// Null in a read-only host: every row renders disabled, exactly like the
  /// reference's `canOpen` gate, and never disappears.
  final void Function(ReevSessionPlanItem item)? onOpen;

  @override
  Widget build(BuildContext context) {
    if (items.isEmpty) return const SizedBox.shrink();
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final sm = context.typography.sm;
    final canOpen = onOpen != null;
    return Semantics(
      container: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: 32,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: Text(
                t.call('chat.statusPanel.sessionPlans'),
                key: const Key('status-session-plans-header'),
                style: context.typography.base.copyWith(
                  color: colors.foregroundSubtle,
                ),
              ),
            ),
          ),
          for (final item in items)
            _sessionPlanRow(context, t, sm, colors, item, canOpen),
        ],
      ),
    );
  }

  Widget _sessionPlanRow(
    BuildContext context,
    ReevRowStrings t,
    TextStyle sm,
    dynamic colors,
    ReevSessionPlanItem item,
    bool canOpen,
  ) {
    final title = item.title ?? t.call('chat.statusPanel.planFallback');
    final label = t.call('chat.statusPanel.openPlan', {'title': title});
    return Semantics(
      button: true,
      enabled: canOpen,
      label: label,
      child: InkWell(
        key: Key('session-plan-${item.toolCallId}'),
        onTap: canOpen ? () => onOpen!(item) : null,
        borderRadius: context.shape.mdRadius,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 32),
          child: Padding(
            padding: const EdgeInsetsDirectional.symmetric(horizontal: 4),
            child: Row(
              children: [
                Icon(Icons.checklist,
                    size: 16, color: colors.foregroundSubtle as Color),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: sm.copyWith(
                      color: canOpen
                          ? colors.foreground
                          : colors.foregroundSubtle,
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

class ReevStatusCapsule extends StatelessWidget {
  const ReevStatusCapsule({
    super.key,
    required this.onExpand,
    this.goalObjective,
    this.goalStatus,
    this.additions,
    this.deletions,
    this.plan = const <ReevPlanItem>[],
    this.works = const <ReevBackgroundWorkItem>[],
    this.runningBash = 0,
    this.runningSubagent = 0,
    this.sessionPlanTitle,
    this.endedWorkflows = 0,
  });

  final VoidCallback onExpand;
  final String? goalObjective;
  final String? goalStatus;
  final int? additions;
  final int? deletions;
  final List<ReevPlanItem> plan;
  final List<ReevBackgroundWorkItem> works;
  final int runningBash;
  final int runningSubagent;
  final String? sessionPlanTitle;
  final int endedWorkflows;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final metric = buildReevStatusMetric(
      context,
      goalObjective: goalObjective,
      goalStatus: goalStatus,
      additions: additions,
      deletions: deletions,
      plan: plan,
      works: works,
      runningBash: runningBash,
      runningSubagent: runningSubagent,
      sessionPlanTitle: sessionPlanTitle,
      endedWorkflows: endedWorkflows,
    );
    if (metric == null) return const SizedBox.shrink();
    return Semantics(
      button: true,
      label: t.call('chat.summaryPanel.showPanel'),
      child: InkWell(
        key: const Key('status-capsule'),
        borderRadius: context.shape.xlRadius,
        onTap: onExpand,
        child: AnimatedContainer(
          duration: context.motion.effective(const Duration(milliseconds: 300)),
          curve: Curves.easeInOut,
          padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s2, vertical: 0),
          constraints: const BoxConstraints(minHeight: 34, maxWidth: 320),
          decoration: BoxDecoration(
            color: colors.card,
            borderRadius: context.shape.xlRadius,
            border: Border.all(color: colors.cardBorder),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [Flexible(child: metric)],
          ),
        ),
      ),
    );
  }
}

/// Status panel: control phase, goal iteration and the turn's file changes
/// (+additions / -deletions, diffAdded/diffRemoved tokens), plus the session's
/// running background works (read-only rows).
/// The reference's unnamed test for a background row: a title that is empty or
/// equal to the work's own id means "no name of its own".
///
/// The equality half is the load-bearing one. Core's `workflowTaskSubject`
/// fallback chain ends at the task id (== runId == workId), and the projection
/// copies a non-empty description into the title verbatim, so a title that
/// happens to be the id is the only reliable signal that nobody named it
/// (ConversationStatusPanel model, the `title` field; the resolution itself is
/// ConversationStatusPanel.tsx:1135). One spelling of the rule for every row in
/// this panel, so the lists cannot drift apart again.
bool _rowUnnamed(String title, String id) => title.isEmpty || title == id;

/// The name a row draws: its own title, or the catalog's generic fallback.
String _rowName(String title, String id, String fallback) =>
    _rowUnnamed(title, id) ? fallback : title;

class ReevStatusPanel extends StatefulWidget {
  const ReevStatusPanel({
    super.key,
    required this.running,
    this.goalObjective,
    this.goalIteration,
    this.goalStatus,
    this.additions,
    this.deletions,
    this.files,
    this.queued = 0,
    this.works = const <ReevBackgroundWorkItem>[],
    this.onCancelWork,
    this.workingSince,
    this.plan = const <ReevPlanItem>[],
    this.runningBash = 0,
    this.runningSubagent = 0,
    this.sessionPlanTitle,
    this.sessionPlans = const <ReevSessionPlanItem>[],
    this.onOpenSessionPlan,
    this.endedWorkflows = 0,
    this.workflowRuns = const <ReevWorkflowRunItem>[],
    this.runningAgents = const <ReevRunningAgentItem>[],
    this.endedAgents = 0,
  });
  final bool running;

  /// Anchor for the live working duration. Null shows the label with no
  /// duration, like the reference without `workStatus.durationMs`.
  final DateTime? workingSince;
  final String? goalObjective;
  final int? goalIteration;

  /// The goal's own status (`active`, `paused`, `verifying`, `notSatisfied`,
  /// `verified`). Null when the projection carries none, which reads as open.
  final String? goalStatus;
  final int? additions;
  final int? deletions;
  final int? files;
  final int queued;

  /// Running background works, already joined to their workflow runs by the
  /// host. Empty hides the section entirely (reference: `works.length === 0
  /// → return null`).
  final List<ReevBackgroundWorkItem> works;

  /// Live counts for the capsule's running-count fallback: terminal works and
  /// subagent children, which the works list does not always carry.
  final int runningBash;
  final int runningSubagent;

  /// Title of the session's latest saved plan, when the projection has one.
  final String? sessionPlanTitle;

  /// The session's plans, newest first (reference `model.sessionPlans`).
  /// Empty hides the section entirely, like the reference
  /// (`if (!sessionPlans) return null`).
  final List<ReevSessionPlanItem> sessionPlans;

  /// Opens a plan in the plan detail tab. Null in a read-only host, and then
  /// the rows render disabled rather than vanishing.
  final void Function(ReevSessionPlanItem item)? onOpenSessionPlan;

  /// Finished workflow runs. Keeps the capsule (and the run directory behind
  /// it) reachable in a session whose only history is finished work.
  final int endedWorkflows;

  /// Live workflow runs (reference WorkflowStatusSection). Empty hides the
  /// section unless [endedWorkflows] is non-zero.
  final List<ReevWorkflowRunItem> workflowRuns;

  /// Live child sessions (reference SubagentStatusSection). Empty hides the
  /// section unless [endedAgents] is non-zero.
  final List<ReevRunningAgentItem> runningAgents;

  /// Child sessions that have finished. There is no agent directory tab to
  /// open from here yet, so the section states the count and offers no row.
  final int endedAgents;

  /// The session's plan/todo steps (snapshot `plan`). Empty hides the
  /// section, like the reference (`if (!plan) return null`).
  final List<ReevPlanItem> plan;

  /// Cancel a running work (v4 `cancelBackgroundWork {workId}`). Null when
  /// the host has no handler, and then no row offers Stop at all - a Stop
  /// with nothing behind it is worse than no Stop.
  ///
  /// Returns the host's own sentence when it refused, null when it accepted: a
  /// Stop that answers a press by going quiet leaves the user watching a run he
  /// asked to stop, with no way to tell whether the press landed.
  final Future<String?> Function(String workId)? onCancelWork;

  /// The reference's `summaryPanelVariantOverride` (v3.18.2 fec9759,
  /// ConversationStatusPanel.tsx:147, :1951; gone at 82a618d4): the panel
  /// starts COLLAPSED as a capsule (`variant === "mini"` at :2081-2107 under
  /// `auto`), and tapping the capsule expands it (`StatusSummaryRow` at :1775,
  /// `onVariantChange("panel")` at :2041-2051).
  @override
  State<ReevStatusPanel> createState() => _ReevStatusPanelState();
}

class _ReevStatusPanelState extends State<ReevStatusPanel> {
  /// The reader's toggle for this mount, or null while the display mode's own
  /// starting state applies. The mode is the one source of truth for how the
  /// panel opens; this only records a deliberate tap afterwards.
  bool? _expandedLocal;

  /// The host's sentence after a refused Stop, cleared by the next accepted one.
  String? _cancelRefusal;

  /// Press Stop: send it, and keep the host's sentence when it refuses. Every
  /// Stop slot on the panel goes through here, so there is one place that
  /// decides what a refusal does.
  Future<void> _pressStop(String workId) async {
    final refusal = await widget.onCancelWork!(workId);
    if (!mounted || refusal == _cancelRefusal) return;
    // A refusal replaces the sentence; an accepted retry clears the old one.
    setState(() => _cancelRefusal = refusal);
  }

  /// The mode [_expandedLocal] was made under. A mode change clears the local
  /// toggle, so the new mode opens the way it says it does.
  ReevStatusDisplayMode? _modeSeen;

  /// Fallback when no [ReevStatusDisplayModeScope] is above the panel.
  ReevStatusDisplayMode _localMode = ReevStatusDisplayMode.auto;

  ReevStatusDisplayMode get _displayMode =>
      ReevStatusDisplayModeScope.maybeOf(context)?.mode ?? _localMode;

  bool get _expanded => _expandedLocal ?? _displayMode.startsExpanded;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final mode = _displayMode;
    if (_modeSeen != mode) {
      _modeSeen = mode;
      _expandedLocal = null;
    }
  }

  void _setExpanded(bool expanded) =>
      setState(() => _expandedLocal = expanded);

  void _setDisplayMode(ReevStatusDisplayMode mode) {
    final controller = ReevStatusDisplayModeScope.maybeOf(context);
    if (controller != null) {
      controller.mode = mode;
      return;
    }
    setState(() => _localMode = mode);
  }

  /// Section open state (reference: workflows open while runs exist, agents
  /// collapsed). Local to the card, like the display mode.
  bool _workflowsOpen = true;
  bool _agentsOpen = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = ReevRowStrings.of(context);
    final sm = context.typography.sm;
    final running = widget.running;
    final goalObjective = widget.goalObjective;
    final goalIteration = widget.goalIteration;
    final files = widget.files;
    final additions = widget.additions;
    final deletions = widget.deletions;
    final queued = widget.queued;
    final works = widget.works;
    final plan = widget.plan;
    final sessionPlans = widget.sessionPlans;
    final workingSince = widget.workingSince;
    final motion = context.motion.effective(const Duration(milliseconds: 300));
    if (!_expanded) {
      return ReevStatusCapsule(
        onExpand: () => _setExpanded(true),
        goalObjective: goalObjective,
        goalStatus: widget.goalStatus,
        additions: additions,
        deletions: deletions,
        plan: plan,
        works: works,
        runningBash: widget.runningBash,
        runningSubagent: widget.runningSubagent,
        sessionPlanTitle: widget.sessionPlanTitle,
        endedWorkflows: widget.endedWorkflows,
      );
    }
    // The card: 320 wide, capped at 64% of the viewport or 512 tall, body
    // scrolls (reference `w-80 max-h-[min(64dvh,32rem)]` + overflow-y-auto).
    // The capsule is a single non-wrapping 34px line by design; the reference's
    // 60dvh popover clamp does not apply to us because this panel is not in a
    // popover.
    final maxHeight = (MediaQuery.sizeOf(context).height * 0.64).clamp(160.0, 512.0);
    return ConstrainedBox(
      constraints: BoxConstraints(maxWidth: 320, maxHeight: maxHeight),
      child: AnimatedContainer(
        duration: motion,
        curve: Curves.easeInOut,
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
        decoration: BoxDecoration(
          color: colors.card,
          borderRadius: context.shape.xlRadius,
          border: Border.all(color: colors.cardBorder),
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(
                  child: running
                      // Reference live indicator: 3x3 breathing dots,
                      // shimmering label and the duration ticking in tenths.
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
                // Reference chrome (:2029-2083): the display-mode menu, then
                // the minimize control, both 24dp icon buttons.
                PopupMenuButton<ReevStatusDisplayMode>(
                  key: const Key('status-display-menu'),
                  tooltip: t('chat.summaryPanel.displayMode'),
                  padding: EdgeInsets.zero,
                  initialValue: _displayMode,
                  onSelected: _setDisplayMode,
                  itemBuilder: (_) => [
                    CheckedPopupMenuItem<ReevStatusDisplayMode>(
                      value: ReevStatusDisplayMode.auto,
                      checked: _displayMode == ReevStatusDisplayMode.auto,
                      child: Text(
                        t('chat.summaryPanel.displayModeAuto'),
                        key: const Key('status-display-mode-auto'),
                        style: sm,
                      ),
                    ),
                    CheckedPopupMenuItem<ReevStatusDisplayMode>(
                      value: ReevStatusDisplayMode.expanded,
                      checked: _displayMode == ReevStatusDisplayMode.expanded,
                      child: Text(
                        t('chat.summaryPanel.displayModeExpanded'),
                        key: const Key('status-display-mode-expanded'),
                        style: sm,
                      ),
                    ),
                    CheckedPopupMenuItem<ReevStatusDisplayMode>(
                      value: ReevStatusDisplayMode.collapsed,
                      checked: _displayMode == ReevStatusDisplayMode.collapsed,
                      child: Text(
                        t('chat.summaryPanel.displayModeCollapsed'),
                        key: const Key('status-display-mode-collapsed'),
                        style: sm,
                      ),
                    ),
                  ],
                  child: SizedBox(
                    width: 32,
                    height: 32,
                    child: Icon(Icons.more_horiz,
                        size: 16, color: colors.foregroundSubtle),
                  ),
                ),
                Semantics(
                  button: true,
                  label: t.call('chat.summaryPanel.showMini'),
                  child: InkWell(
                    key: const Key('status-collapse'),
                    borderRadius: context.shape.fullRadius,
                    onTap: () => _setExpanded(false),
                    child: SizedBox(
                      width: 32,
                      height: 32,
                      child: Icon(Icons.close_fullscreen,
                          size: 14, color: colors.foregroundSubtle),
                    ),
                  ),
                ),
              ],
            ),
            Flexible(
              child: SingleChildScrollView(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (goalObjective != null) ...[
                      const SizedBox(height: ReevSpacing.s1),
                      Text(
                        '${t('chat.goalBanner.label')}: $goalObjective'
                        '${goalIteration != null ? ' · ${t('chat.summaryPanel.goalIterationValue', {'count': goalIteration})}' : ''}',
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                        style: sm.copyWith(color: colors.foregroundSubtle),
                      ),
                    ],
                    if (sessionPlans.isNotEmpty) ...[
                      const SizedBox(height: ReevSpacing.s2),
                      Divider(height: 1, color: colors.cardBorder),
                      const SizedBox(height: ReevSpacing.s1),
                      ReevStatusSessionPlansSection(
                        items: sessionPlans,
                        onOpen: widget.onOpenSessionPlan,
                      ),
                    ],
                    if (plan.isNotEmpty) ...[
                      const SizedBox(height: ReevSpacing.s2),
                      Divider(height: 1, color: colors.cardBorder),
                      const SizedBox(height: ReevSpacing.s1),
                      ReevStatusPlanSection(items: plan),
                    ],
                    if (files != null) ...[
                      const SizedBox(height: ReevSpacing.s1),
                      Wrap(
                        spacing: ReevSpacing.s2,
                        children: [
                          Text(
                            t('chat.row.status.files', {'files': files}),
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
                          t('chat.backgroundWorks.header',
                              {'count': works.length}),
                          key: const Key('status-panel-works-header'),
                          style: context.typography.base.copyWith(
                            color: colors.foreground,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                      for (final w in works)
                        // Every work row is the same height, whether or not it
                        // carries Stop: the trailing slot is always 44x44 and
                        // only its contents change. Otherwise a row shrinks the
                        // moment its job stops being cancellable and the list
                        // reflows under the user's eyes.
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
                                  child: Column(
                                    crossAxisAlignment:
                                        CrossAxisAlignment.start,
                                    mainAxisSize: MainAxisSize.min,
                                    children: [
                                      Text(
                                        // Same rule as the workflow rows
                                        // below: an id is never shown to a
                                        // reader as a name.
                                        _rowName(
                                            w.title,
                                            w.workId,
                                            t('chat.toolCall.workflow'
                                                '.fallbackName')),
                                        maxLines: 2,
                                        overflow: TextOverflow.ellipsis,
                                        style: sm.copyWith(
                                            color: _rowUnnamed(
                                                    w.title, w.workId)
                                                ? colors.foregroundSubtle
                                                : colors.foreground),
                                      ),
                                      // Reference ConversationStatusPanel.tsx:1011,
                                      // now - work.startedAt, ticking while any
                                      // work is listed (:1046).
                                      if (w.startedAt != null)
                                        _WorkElapsed(
                                          key: Key(
                                              'status-panel-work-elapsed-${w.workId}'),
                                          startedAt: w.startedAt!,
                                          style: sm.copyWith(
                                              color: colors.foregroundSubtle),
                                        ),
                                    ],
                                  ),
                                ),
                                if (w.settled != null && w.total != null)
                                  Padding(
                                    padding: const EdgeInsetsDirectional.only(
                                      start: ReevSpacing.s2,
                                    ),
                                    child: Text(
                                      '\u2066${w.settled}/${w.total}\u2069',
                                      style: sm.copyWith(
                                          color: colors.foregroundSubtle),
                                    ),
                                  ),
                                // The slot is reserved on every row; it only
                                // has contents when this work can be cancelled.
                                SizedBox(
                                  width: 44,
                                  height: 44,
                                  child: !(w.cancellable &&
                                          widget.onCancelWork != null)
                                      ? null
                                      : Padding(
                                          padding:
                                              const EdgeInsetsDirectional.only(
                                            start: ReevSpacing.s1,
                                          ),
                                          // Visual stays the reference's
                                          // 24dp-tall text button; the box gives
                                          // the thumb a real 44x44 hit area.
                                          child: SizedBox(
                                            width: 44,
                                            height: 44,
                                            child: TextButton(
                                              key: Key(
                                                'status-panel-work-stop-${w.workId}',
                                              ),
                                              style: TextButton.styleFrom(
                                                minimumSize:
                                                    const Size(44, 24),
                                                tapTargetSize:
                                                    MaterialTapTargetSize
                                                        .shrinkWrap,
                                                padding: EdgeInsets.zero,
                                                alignment: Alignment.center,
                                                visualDensity:
                                                    VisualDensity.compact,
                                              ),
                                              onPressed: () =>
                                                  _pressStop(w.workId),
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
                    // A refused Stop says so, on the panel that holds the run.
                    if (_cancelRefusal != null)
                      Padding(
                        key: const Key('status-panel-work-stop-refusal'),
                        padding: const EdgeInsetsDirectional.only(
                            top: ReevSpacing.s1),
                        child: Text(
                          _cancelRefusal!,
                          style: sm.copyWith(color: colors.destructive),
                        ),
                      ),
                    ..._workflowSection(context, t, sm, colors),
                    ..._agentSection(context, t, sm, colors),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  /// Reference WorkflowStatusSection: live runs, then the ended-run count.
  /// Both the rows and the footer are read-only: this app has no workflow run
  /// detail route and no run directory tab, so a row that opened something
  /// would be a dead control. Stop stays, because it has a real command.
  List<Widget> _workflowSection(BuildContext context, ReevRowStrings t,
      TextStyle sm, ReevColors colors) {
    final runs = widget.workflowRuns;
    final ended = widget.endedWorkflows;
    if (runs.isEmpty && ended <= 0) return const [];
    return [
      const SizedBox(height: ReevSpacing.s2),
      Divider(height: 1, color: colors.cardBorder),
      const SizedBox(height: ReevSpacing.s1),
      _sectionHeader(
        context,
        t,
        colors,
        key: const Key('status-panel-workflows-header'),
        title: t('chat.statusPanel.workflows'),
        trailing: runs.isEmpty
            ? null
            : t('chat.statusPanel.workflowsLive', {'count': runs.length}),
        open: _workflowsOpen,
        onToggle: () => setState(() => _workflowsOpen = !_workflowsOpen),
      ),
      if (_workflowsOpen)
        for (final r in runs)
          ConstrainedBox(
            key: Key('status-panel-workflow-${r.runId}'),
            constraints: const BoxConstraints(minHeight: 44),
            child: Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: [
                  Padding(
                    padding: const EdgeInsetsDirectional.only(
                        top: 2, end: ReevSpacing.s2),
                    child: Icon(Icons.account_tree_outlined,
                        size: 16, color: colors.foregroundSubtle),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          // Same rule as the works rows above; the equality
                          // half lives in _rowUnnamed.
                          _rowName(
                              r.title,
                              r.runId,
                              t('chat.toolCall.workflow.fallbackName')),
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: sm.copyWith(
                            color: _rowUnnamed(r.title, r.runId)
                                ? colors.foregroundSubtle
                                : colors.foreground,
                          ),
                        ),
                        Text(
                          r.settled != null && r.total != null
                              ? '\u2066${r.settled}/${r.total}\u2069'
                              : r.status == 'pending'
                                  ? t('chat.toolCall.workflow.run.status.pending')
                                  : r.status == 'running'
                                      ? t('chat.toolCall.workflow.run.status.running')
                                      : '',
                          style: sm.copyWith(color: colors.foregroundSubtle),
                        ),
                      ],
                    ),
                  ),
                  _stopSlot(t, sm, r.workId, r.cancellable, r.runId,
                      'status-panel-workflow-stop'),
                ],
              ),
            ),
          ),
      if (ended > 0)
        Padding(
          padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
          child: Text(
            '${t('chat.statusPanel.endedWorkflows')} · \u2066$ended\u2069',
            key: const Key('status-panel-ended-workflows'),
            style: sm.copyWith(color: colors.foregroundSubtle),
          ),
        ),
    ];
  }

  /// Reference SubagentStatusSection: live children with their elapsed time,
  /// then the ended count. Collapsed by default, like the reference.
  List<Widget> _agentSection(BuildContext context, ReevRowStrings t,
      TextStyle sm, ReevColors colors) {
    final agents = widget.runningAgents;
    final ended = widget.endedAgents;
    if (agents.isEmpty && ended <= 0) return const [];
    final now = ReevRowClock.of(context)();
    return [
      const SizedBox(height: ReevSpacing.s2),
      Divider(height: 1, color: colors.cardBorder),
      const SizedBox(height: ReevSpacing.s1),
      _sectionHeader(
        context,
        t,
        colors,
        key: const Key('status-panel-agents-header'),
        title: t('chat.statusPanel.agents'),
        trailing: agents.isEmpty
            ? null
            : t('chat.statusPanel.runningAgentsValue', {'count': agents.length}),
        open: _agentsOpen,
        onToggle: () => setState(() => _agentsOpen = !_agentsOpen),
      ),
      if (_agentsOpen)
        for (final a in agents)
          ConstrainedBox(
            key: Key('status-panel-agent-${a.childSessionId}'),
            constraints: const BoxConstraints(minHeight: 44),
            child: Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: [
                  Padding(
                    padding: const EdgeInsetsDirectional.only(
                        top: 2, end: ReevSpacing.s2),
                    child: Icon(Icons.smart_toy_outlined,
                        size: 16, color: colors.foregroundSubtle),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          // The reference draws the subagent's own title here
                          // and nothing else (ConversationStatusPanel.tsx, the
                          // running-subagent row: `{subagent.title}`). It has
                          // no id fallback, and a child session id is not a
                          // name, so an unnamed child draws no name rather than
                          // an engine id. Its elapsed time and Stop still draw,
                          // so the row keeps its height and its affordances.
                          a.title,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: sm.copyWith(color: colors.foreground),
                        ),
                        if (a.startedAt != null)
                          Text(
                            _elapsed(now.difference(a.startedAt!)),
                            style: sm.copyWith(
                                color: colors.foregroundSubtle),
                          ),
                      ],
                    ),
                  ),
                  _stopSlot(t, sm, a.workId, a.cancellable, a.childSessionId,
                      'status-panel-agent-stop'),
                ],
              ),
            ),
          ),
      if (ended > 0)
        Padding(
          padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s1),
          child: Text(
            '${t('chat.statusPanel.endedAgents')} · \u2066$ended\u2069',
            key: const Key('status-panel-ended-agents'),
            style: sm.copyWith(color: colors.foregroundSubtle),
          ),
        ),
    ];
  }

  /// A section header that opens and closes its rows (reference StatusSection:
  /// title, trailing count, chevron).
  Widget _sectionHeader(
    BuildContext context,
    ReevRowStrings t,
    ReevColors colors, {
    required Key key,
    required String title,
    required String? trailing,
    required bool open,
    required VoidCallback onToggle,
  }) {
    return Semantics(
      button: true,
      expanded: open,
      child: InkWell(
        key: key,
        borderRadius: context.shape.smRadius,
        onTap: onToggle,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 36),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  title,
                  style: context.typography.base.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
              if (trailing != null)
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                      start: ReevSpacing.s2),
                  child: Text(trailing,
                      style: context.typography.sm
                          .copyWith(color: colors.foregroundSubtle)),
                ),
              Icon(
                open ? Icons.expand_less : Icons.expand_more,
                size: 16,
                color: colors.foregroundSubtle,
              ),
            ],
          ),
        ),
      ),
    );
  }

  /// The Stop slot: always reserved at the same size so a row does not reflow
  /// when a work stops being cancellable. Empty when there is no handler or
  /// no work id, which is the same rule as the works section.
  Widget _stopSlot(ReevRowStrings t, TextStyle sm, String? workId,
      bool cancellable, String id, String keyPrefix) {
    final onCancel = widget.onCancelWork;
    return SizedBox(
      width: 44,
      height: 44,
      child: workId == null || !cancellable || onCancel == null
          ? null
          : TextButton(
              key: Key('$keyPrefix-$id'),
              style: TextButton.styleFrom(
                minimumSize: const Size(44, 24),
                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                padding: EdgeInsets.zero,
                alignment: Alignment.center,
                visualDensity: VisualDensity.compact,
              ),
              onPressed: () => _pressStop(workId),
              child: Text(t('chat.statusPanel.runningStop'), style: sm),
            ),
    );
  }
}

/// Compact elapsed label for a running child: `12s`, `3m 5s`, `2h 4m`.
/// Numbers stay Western digits in both directions, like the reference's
/// tabular duration.
String _elapsed(Duration d) {
  final s = d.inSeconds;
  if (s < 60) return '${s}s';
  if (s < 3600) {
    final m = s ~/ 60;
    final rest = s % 60;
    return rest == 0 ? '${m}m' : '${m}m ${rest}s';
  }
  final h = s ~/ 3600;
  final m = (s % 3600) ~/ 60;
  return m == 0 ? '${h}h' : '${h}h ${m}m';
}

String _compact(int n) {
  if (n >= 1000000) return '${(n / 1000000).toStringAsFixed(1)}M';
  if (n >= 1000) return '${(n / 1000).toStringAsFixed(1)}K';
  return '$n';
}

/// `Running for 3m 12s` for a background work, from the wire's start time.
///
/// The count is `clock - startedAt`, floored to whole seconds and never below
/// 1 (reference formatBackgroundTaskElapsedLabel). The clock is the row clock,
/// so a golden pins it; the label re-reads it once a second while mounted.
class _WorkElapsed extends StatefulWidget {
  const _WorkElapsed({super.key, required this.startedAt, required this.style});
  final DateTime startedAt;
  final TextStyle style;

  @override
  State<_WorkElapsed> createState() => _WorkElapsedState();
}

class _WorkElapsedState extends State<_WorkElapsed> {
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final now = ReevRowClock.of(context)();
    final ms = now.difference(widget.startedAt).inMilliseconds;
    final total = ms < 1000 ? 1 : ms ~/ 1000;
    final t = ReevRowStrings.of(context);
    final label = total >= 60
        ? t.call('chat.longRunning.elapsedMinutesSeconds',
            {'minutes': '${total ~/ 60}', 'seconds': '${total % 60}'})
        : t.call('chat.longRunning.elapsedSeconds', {'seconds': '$total'});
    return Text(label, style: widget.style, maxLines: 1);
  }
}
