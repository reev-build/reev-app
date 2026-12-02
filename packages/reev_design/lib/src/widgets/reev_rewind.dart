import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import 'reev_badge.dart';
import 'reev_button.dart';
import 'reev_feedback.dart';
import 'reev_panda.dart';
import 'reev_states.dart';

/// Rewind UI: turn timeline, restore dry-run file list, conflict state.
/// Spec: docs/SPEC_REWIND.md.

enum ReevTurnStatus { done, current, upcoming, failed }

/// One turn on the rewind timeline.
class ReevTurn {
  const ReevTurn({
    required this.title,
    required this.timeLabel,
    this.status = ReevTurnStatus.done,
    this.selected = false,
    this.statusLabel,
  });
  final String title;
  final String timeLabel;

  /// Localized spoken status (done/current/failed/upcoming). Status is only
  /// color/icon visually, so screen readers need this.
  final String? statusLabel;
  final ReevTurnStatus status;
  final bool selected;
}

/// Vertical turn timeline on a directional start rail. The current turn's
/// dot pulses; static under reduced motion. Rows are 44 minimum.
class ReevTurnTimeline extends StatefulWidget {
  const ReevTurnTimeline({super.key, required this.turns, this.onSelect});

  final List<ReevTurn> turns;
  final ValueChanged<int>? onSelect;

  @override
  State<ReevTurnTimeline> createState() => _ReevTurnTimelineState();
}

class _ReevTurnTimelineState extends State<ReevTurnTimeline>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c;

  @override
  void initState() {
    super.initState();
    _c = AnimationController(vsync: this, duration: ReevMotion.pulseD);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (context.motion.reduceMotion) {
      _c.stop();
    } else {
      _c.repeat(reverse: true);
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
    return AnimatedBuilder(
      animation: _c,
      builder: (context, _) => Column(
        children: [
          for (var i = 0; i < widget.turns.length; i++)
            _turnRow(context, i, colors, typography),
        ],
      ),
    );
  }

  Widget _turnRow(
    BuildContext context,
    int i,
    dynamic colors,
    dynamic typography,
  ) {
    final t = widget.turns[i];
    final last = i == widget.turns.length - 1;
    final (Color dot, IconData? icon) = switch (t.status) {
      ReevTurnStatus.done => (colors.success, Icons.check_rounded),
      ReevTurnStatus.current => (colors.brand, null),
      ReevTurnStatus.upcoming => (colors.border, null),
      ReevTurnStatus.failed => (colors.destructive, Icons.close_rounded),
    };
    final pulse = t.status == ReevTurnStatus.current && !_c.isDismissed
        ? 0.6 + 0.4 * _c.value
        : 1.0;
    return Semantics(
      button: true,
      selected: t.selected,
      excludeSemantics: true,
      label: [
        t.title,
        if (t.statusLabel != null) t.statusLabel!,
        t.timeLabel,
      ].join(', '),
      onTap: widget.onSelect == null ? null : () => widget.onSelect!(i),
      child: InkWell(
        onTap: widget.onSelect == null ? null : () => widget.onSelect!(i),
        child: ConstrainedBox(
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Column(
                children: [
                  Opacity(
                    opacity: pulse,
                    child: Container(
                      width: 20,
                      height: 20,
                      decoration: BoxDecoration(
                        color: dot,
                        shape: BoxShape.circle,
                      ),
                      child: icon == null
                          ? null
                          : Icon(icon, size: 12, color: colors.background),
                    ),
                  ),
                  if (!last)
                    Container(width: 2, height: 24, color: colors.border),
                ],
              ),
              const SizedBox(width: ReevSpacing.s3),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      t.title,
                      style: typography.base.copyWith(
                        fontWeight: t.selected
                            ? FontWeight.w600
                            : FontWeight.w400,
                        color: t.status == ReevTurnStatus.upcoming
                            ? reevLegibleText(
                                colors.foregroundSubtlest,
                                colors.background,
                                colors.foreground,
                              )
                            : colors.foreground,
                      ),
                    ),
                    Text(
                      t.timeLabel,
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
              if (t.selected)
                Icon(
                  Icons.undo_rounded,
                  size: 16,
                  color: reevAccentOn(colors, colors.background),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Kind of change a restore would make to one file.
enum ReevRestoreChange { added, modified, deleted }

/// Localized markers for the change badges.
typedef ReevChangeLabels = ({String added, String modified, String deleted});

class ReevRestoreFile {
  const ReevRestoreFile({
    required this.path,
    required this.change,
    this.linesLabel = '',
    this.selected = true,
  });
  final String path;
  final ReevRestoreChange change;
  final String linesLabel;
  final bool selected;
}

/// Dry-run list: what a rewind would restore, per file, with a checkbox per
/// row so the user can exclude files before committing. Paths are mono and
/// always LTR.
class ReevRestoreDryRunList extends StatelessWidget {
  const ReevRestoreDryRunList({
    super.key,
    required this.files,
    required this.changeLabels,
    this.onToggle,
  });

  final List<ReevRestoreFile> files;

  /// Localized change markers (ScreensL10n rewindChangeAdded/Modified/
  /// Deleted). Never Latin letters in an Arabic UI.
  final ReevChangeLabels changeLabels;
  final ValueChanged<int>? onToggle;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < files.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Semantics(
            container: true,
            excludeSemantics: true,
            checked: files[i].selected,
            label: [
              files[i].path,
              if (files[i].linesLabel.isNotEmpty) files[i].linesLabel,
            ].join(', '),
            onTap: onToggle == null ? null : () => onToggle!(i),
            child: InkWell(
              onTap: onToggle == null ? null : () => onToggle!(i),
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Row(
                  children: [
                    Checkbox(
                      value: files[i].selected,
                      onChanged: onToggle == null ? null : (_) => onToggle!(i),
                    ),
                    ReevBadge(
                      status: switch (files[i].change) {
                        ReevRestoreChange.added => ReevBadgeStatus.success,
                        ReevRestoreChange.modified => ReevBadgeStatus.warning,
                        ReevRestoreChange.deleted =>
                          ReevBadgeStatus.destructive,
                      },
                      label: switch (files[i].change) {
                        ReevRestoreChange.added => changeLabels.added,
                        ReevRestoreChange.modified => changeLabels.modified,
                        ReevRestoreChange.deleted => changeLabels.deleted,
                      },
                    ),
                    const SizedBox(width: ReevSpacing.s2),
                    Expanded(
                      child: Text(
                        files[i].path,
                        textDirection: TextDirection.ltr,
                        // End-align in RTL: the paragraph is pinned LTR, so end
                        // is the row's start edge, away from the line counts.
                        textAlign:
                            Directionality.of(context) == TextDirection.rtl
                            ? TextAlign.end
                            : TextAlign.start,
                        overflow: TextOverflow.ellipsis,
                        style: typography.monoBase,
                      ),
                    ),
                    if (files[i].linesLabel.isNotEmpty)
                      Text(
                        files[i].linesLabel,
                        textDirection: TextDirection.ltr,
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
            ),
          ),
        ],
      ],
    );
  }
}

/// Conflict state: rewinding would clobber newer local edits. Lists the
/// conflicted paths and offers both resolutions; never silent.
class ReevRewindConflict extends StatelessWidget {
  const ReevRewindConflict({
    super.key,
    required this.paths,
    required this.title,
    required this.keepLabel,
    required this.overwriteLabel,
    this.onKeep,
    this.onOverwrite,
  });

  final List<String> paths;
  final String title;
  final String keepLabel;
  final String overwriteLabel;
  final VoidCallback? onKeep;
  final VoidCallback? onOverwrite;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Container(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      decoration: BoxDecoration(
        color: colors.warning.withValues(alpha: 0.10),
        borderRadius: BorderRadius.circular(context.shape.md),
        border: Border.all(color: colors.warning.withValues(alpha: 0.4)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Icon(
                Icons.warning_amber_rounded,
                size: 18,
                color: reevLegibleOn(
                  colors.warning,
                  colors.background,
                  colors.foreground,
                  min: 3.0,
                ),
              ),
              const SizedBox(width: ReevSpacing.s2),
              Expanded(
                child: Text(
                  title,
                  style: typography.base.copyWith(fontWeight: FontWeight.w600),
                ),
              ),
            ],
          ),
          const SizedBox(height: ReevSpacing.s2),
          for (final p in paths)
            Text(
              p,
              textDirection: TextDirection.ltr,
              style: typography.monoBase.copyWith(
                color: reevLegibleText(
                  colors.foregroundSubtle,
                  colors.background,
                  colors.foreground,
                ),
              ),
            ),
          const SizedBox(height: ReevSpacing.s3),
          Wrap(
            alignment: WrapAlignment.end,
            spacing: ReevSpacing.s2,
            runSpacing: ReevSpacing.s2,
            children: [
              ReevButton(
                label: keepLabel,
                variant: ReevButtonVariant.ghost,
                size: ReevButtonSize.compact,
                onPressed: onKeep,
              ),
              ReevButton(
                label: overwriteLabel,
                variant: ReevButtonVariant.destructive,
                size: ReevButtonSize.compact,
                onPressed: onOverwrite,
              ),
            ],
          ),
        ],
      ),
    );
  }
}

/// Rewind screen with its states.
class ReevRewindView extends StatelessWidget {
  const ReevRewindView({
    super.key,
    required this.state,
    required this.emptyTitle,
    required this.errorTitle,
    required this.retryLabel,
    required this.offlineLabel,
    required this.changeLabels,
    required this.conflictTitle,
    required this.keepLabel,
    required this.overwriteLabel,
    this.offline = false,
    this.turns = const [],
    this.files = const [],
    this.conflicts = const [],
    this.onSelectTurn,
    this.onToggleFile,
    this.onKeep,
    this.onOverwrite,
    this.onRetry,
  });

  final ReevViewState state;
  final bool offline;
  final List<ReevTurn> turns;
  final List<ReevRestoreFile> files;
  final List<String> conflicts;
  final ValueChanged<int>? onSelectTurn;
  final ValueChanged<int>? onToggleFile;
  final VoidCallback? onKeep;
  final VoidCallback? onOverwrite;
  final VoidCallback? onRetry;
  final String emptyTitle;
  final String errorTitle;
  final String retryLabel;
  final String offlineLabel;
  final ReevChangeLabels changeLabels;
  final String conflictTitle;
  final String keepLabel;
  final String overwriteLabel;

  @override
  Widget build(BuildContext context) {
    final content = ListView(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      children: [
        if (offline) ...[
          ReevOfflineBanner(label: offlineLabel),
          const SizedBox(height: ReevSpacing.s4),
        ],
        if (conflicts.isNotEmpty) ...[
          ReevRewindConflict(
            paths: conflicts,
            title: conflictTitle,
            keepLabel: keepLabel,
            overwriteLabel: overwriteLabel,
            onKeep: onKeep,
            onOverwrite: onOverwrite,
          ),
          const SizedBox(height: ReevSpacing.s4),
        ],
        ReevTurnTimeline(turns: turns, onSelect: onSelectTurn),
        const SizedBox(height: ReevSpacing.s4),
        ReevRestoreDryRunList(
          files: files,
          changeLabels: changeLabels,
          onToggle: onToggleFile,
        ),
      ],
    );
    return ReevStateView(
      state: state,
      empty: ReevEmptyState(
        icon: Icons.history_rounded,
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
