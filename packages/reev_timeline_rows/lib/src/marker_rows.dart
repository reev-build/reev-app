import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';
import 'views.dart';

/// Divider chrome shared by every visible timelineMarker: thin rule, centered
/// icon + label, rule. While [running] the icon is hidden and the label is
/// brand-tinted (the web uses an animated gradient text).
class ReevMarkerDivider extends StatelessWidget {
  const ReevMarkerDivider({
    super.key,
    required this.label,
    this.icon,
    this.running = false,
    this.onTap,
    this.markerType,
  });
  final String label;
  final IconData? icon;
  final bool running;
  final VoidCallback? onTap;
  final String? markerType;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final rule = Expanded(
      child: Container(height: 1, color: colors.border.withValues(alpha: 0.5)),
    );
    final fg = running ? colors.brand : colors.foregroundSubtle;
    final content = Padding(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s4,
        vertical: ReevSpacing.s2,
      ),
      child: Row(
        children: [
          rule,
          const SizedBox(width: ReevSpacing.s3),
          Flexible(
            flex: 6,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (!running && icon != null) ...[
                  Icon(icon, size: 14, color: colors.foregroundSubtle),
                  const SizedBox(width: 6),
                ],
                Flexible(
                  child: Text(
                    label,
                    textAlign: TextAlign.center,
                    style: context.typography.base.copyWith(
                      color: fg,
                      fontWeight: running ? FontWeight.w500 : null,
                      decoration: onTap != null ? TextDecoration.underline : null,
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: ReevSpacing.s3),
          rule,
        ],
      ),
    );
    final child = onTap == null
        ? content
        : InkWell(
            onTap: onTap,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
              child: Center(child: content),
            ),
          );
    return Semantics(
      container: true,
      label: label,
      button: onTap != null,
      excludeSemantics: true,
      child: KeyedSubtree(key: ValueKey('marker-${markerType ?? 'x'}'), child: child),
    );
  }
}

typedef ReevModelLabel = String Function(String provider, String model);
String _defaultModelLabel(String p, String m) => p.isEmpty ? m : '$p/$m';

/// compact: running / success / failed / noop / cancelled.
class ReevCompactMarker extends StatelessWidget {
  const ReevCompactMarker({super.key, required this.view});
  final TimelineMarkerView view;
  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final status = view.str('status') ?? 'success';
    final origin = view.str('origin') ?? 'manual';
    final key = switch (status) {
      'running' => 'started',
      'noop' => 'skipped',
      'cancelled' => 'interrupted',
      'failed' => 'failed',
      _ => origin == 'auto' ? 'completedAuto' : 'completed',
    };
    return ReevMarkerDivider(
      markerType: 'compact',
      label: t('chat.contextCompaction.$key'),
      icon: Icons.archive_outlined,
      running: status == 'running',
    );
  }
}

/// forkNotice: tappable when [onNavigate] is given (jump to parent session).
class ReevForkNoticeMarker extends StatelessWidget {
  const ReevForkNoticeMarker({super.key, required this.view, this.onNavigate});
  final TimelineMarkerView view;
  final void Function(String parentSessionId, int parentRowId)? onNavigate;
  @override
  Widget build(BuildContext context) {
    final parent = view.str('parentSessionId');
    final nav = onNavigate;
    return ReevMarkerDivider(
      markerType: 'forkNotice',
      label: ReevRowStrings.of(context)('chat.message.fork.derivedFrom'),
      icon: Icons.call_split,
      onTap: nav == null || parent == null
          ? null
          : () => nav(parent, view.integer('parentRowId') ?? 0),
    );
  }
}

/// modelChange: source-less variant is "Using X" without an arrow icon;
/// with a source it is "Model switched A → B".
class ReevModelChangeMarker extends StatelessWidget {
  const ReevModelChangeMarker({super.key, required this.view, this.modelLabel = _defaultModelLabel});
  final TimelineMarkerView view;
  final ReevModelLabel modelLabel;
  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final to = modelLabel(view.str('toProvider') ?? '', view.str('toModel') ?? '');
    final fromModel = view.str('fromModel');
    final fromProvider = view.str('fromProvider');
    if (fromModel == null || fromProvider == null) {
      return ReevMarkerDivider(
        markerType: 'modelChange',
        label: t('chat.modelChange.using', {'model': to}),
      );
    }
    return ReevMarkerDivider(
      markerType: 'modelChange',
      label: t('chat.modelChange.switched', {'from': modelLabel(fromProvider, fromModel), 'to': to}),
      icon: Icons.swap_horiz,
    );
  }
}

/// goalVerify: "Iteration N · Verifying goal / Goal complete / Goal incomplete".
class ReevGoalVerifyMarker extends StatelessWidget {
  const ReevGoalVerifyMarker({super.key, required this.view});
  final TimelineMarkerView view;
  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final outcome = view.str('outcome') ?? 'running';
    final status = switch (outcome) {
      'running' => 'chat.goalVerification.checking',
      'pass' => 'chat.goalVerification.complete',
      _ => 'chat.goalVerification.incomplete',
    };
    final iter = t('chat.summaryPanel.goalIterationValue', {'count': view.integer('iteration') ?? 0});
    return ReevMarkerDivider(
      markerType: 'goalVerify',
      label: '$iter · ${t(status)}',
      icon: Icons.flag_outlined,
      running: outcome == 'running',
    );
  }
}

/// worktreeCreated: the "Worktree created" history item, drawn as an
/// expandable output block and not as a divider (reference
/// ConversationRowView.tsx:1793-1798, which intercepts this marker before the
/// divider component, then WorktreeCreatedMarker.tsx and WorktreeOutputBlock.tsx
/// @82a618d4). Collapsed by default (`defaultExpanded = false`), because the
/// git output is long and the row is history, not a result to read now.
class ReevWorktreeCreatedMarker extends StatefulWidget {
  const ReevWorktreeCreatedMarker({super.key, required this.view});
  final TimelineMarkerView view;
  @override
  State<ReevWorktreeCreatedMarker> createState() => _ReevWorktreeCreatedMarkerState();
}

class _ReevWorktreeCreatedMarkerState extends State<ReevWorktreeCreatedMarker> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final t = ReevRowStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;
    final output = widget.view.str('output') ?? '';
    // The reference keys the control on `output.trim().length > 0`: an empty
    // output is not expandable and shows no chevron.
    final hasOutput = output.trim().isNotEmpty;
    final label = t(_open
        ? 'git.managedWorktree.creation.hideOutput'
        : 'git.managedWorktree.creation.showOutput');
    return Padding(
      key: const Key('worktree-created-marker'),
      padding: const EdgeInsetsDirectional.symmetric(vertical: ReevSpacing.s1),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Semantics(
            button: hasOutput,
            expanded: hasOutput ? _open : null,
            label: label,
            child: InkWell(
              onTap: hasOutput ? () => setState(() => _open = !_open) : null,
              borderRadius: BorderRadius.circular(ReevSpacing.s2),
              child: Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s1,
                  vertical: ReevSpacing.s1,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(Icons.account_tree_outlined, size: 16, color: colors.foregroundSubtle),
                    const SizedBox(width: ReevSpacing.s2),
                    Flexible(
                      child: Text(
                        t('git.managedWorktree.created.title'),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: typography.base.copyWith(color: colors.foregroundSubtle),
                      ),
                    ),
                    if (hasOutput) ...[
                      const SizedBox(width: ReevSpacing.s2),
                      Icon(
                        _open ? Icons.expand_less : Icons.expand_more,
                        size: 14,
                        color: colors.foregroundSubtle,
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
          if (hasOutput && _open)
            Container(
              key: const Key('worktree-created-output'),
              width: double.infinity,
              margin: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              constraints: const BoxConstraints(maxHeight: 240),
              decoration: BoxDecoration(
                color: colors.card,
                borderRadius: BorderRadius.circular(ReevSpacing.s2),
                border: Border.all(color: colors.cardBorder),
              ),
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s3,
                vertical: ReevSpacing.s2,
              ),
              child: SingleChildScrollView(
                child: Text(
                  output,
                  style: typography.monoBase.copyWith(
                    fontSize: typography.sm.fontSize,
                    color: colors.foreground,
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// goalSet, forkCreated, retryNotice, checkpointRestored: produced by the
/// projection but intentionally invisible in the original (default branch
/// returns null). Kept as explicit widgets so the contract is tested.
class ReevHiddenMarker extends StatelessWidget {
  const ReevHiddenMarker({super.key, required this.view});
  final TimelineMarkerView view;
  @override
  Widget build(BuildContext context) => const SizedBox.shrink();
}

class ReevTimelineMarkerRow extends StatelessWidget {
  const ReevTimelineMarkerRow({
    super.key,
    required this.view,
    this.onNavigateToRow,
    this.modelLabel = _defaultModelLabel,
  });
  final TimelineMarkerView view;
  final void Function(String parentSessionId, int parentRowId)? onNavigateToRow;
  final ReevModelLabel modelLabel;
  @override
  Widget build(BuildContext context) => switch (view.type) {
        MarkerType.compact => ReevCompactMarker(view: view),
        MarkerType.forkNotice => ReevForkNoticeMarker(view: view, onNavigate: onNavigateToRow),
        MarkerType.modelChange => ReevModelChangeMarker(view: view, modelLabel: modelLabel),
        MarkerType.goalVerify => ReevGoalVerifyMarker(view: view),
        MarkerType.worktreeCreated => ReevWorktreeCreatedMarker(view: view),
        _ => ReevHiddenMarker(view: view),
      };
}
