import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

import '../controllers.dart';
import '../display.dart';
import '../models.dart';
import '../review_notes.dart';
import '../strings.dart';
import 'common.dart';
import 'diff_view.dart';
import 'mobile_extras.dart';

/// Per-file actions of the card's context menu. A null callback disables the
/// entry (the original disables "open in file manager" when unsupported and
/// "reveal in file tree" when no tree is mounted).
class GitFileActions {
  const GitFileActions({
    this.copyAbsolutePath,
    this.copyRelativePath,
    this.revealInFileTree,
    this.onOpenFile,
    this.onStageToggle,
  });

  /// Mobile extra (not in the original): swipe a collapsed row to stage it
  /// (unstaged source) or unstage it (staged source). Null disables swiping.
  final void Function(GitFileChange change, bool stage)? onStageToggle;

  /// Diff-header "open file": the shell wires this to the side pane.
  final void Function(GitFileChange change)? onOpenFile;
  final void Function(GitFileChange change)? copyAbsolutePath;
  final void Function(GitFileChange change)? copyRelativePath;
  final void Function(GitFileChange change)? revealInFileTree;

  /// Clipboard-backed copy actions (workspace-relative path is what the
  /// original copies for "relative").
  factory GitFileActions.clipboard({
    required String workspacePath,
    void Function(GitFileChange change)? revealInFileTree,
    void Function(GitFileChange change)? onOpenFile,
    void Function(String copied)? onCopied,
  }) {
    String abs(GitFileChange c) {
      final p = c.path.replaceAll('\\', '/');
      if (p.startsWith('/') || RegExp(r'^[A-Za-z]:/').hasMatch(p)) {
        return c.path;
      }
      final base = workspacePath.replaceFirst(RegExp(r'[\\/]+$'), '');
      return '$base/$p';
    }

    return GitFileActions(
      copyAbsolutePath: (c) {
        Clipboard.setData(ClipboardData(text: abs(c)));
        onCopied?.call(abs(c));
      },
      copyRelativePath: (c) {
        Clipboard.setData(ClipboardData(text: c.workspaceRelativePath));
        onCopied?.call(c.workspaceRelativePath);
      },
      revealInFileTree: revealInFileTree,
      onOpenFile: onOpenFile,
    );
  }
}

const gitChangeRowHeight = ReevSpacing.minTouchTarget;

/// The right-side "Git" pane: source selector + refresh, then the list of
/// changed files; tapping a file expands its diff inline.
class GitPane extends StatefulWidget {
  const GitPane({
    super.key,
    required this.controller,
    this.actions = const GitFileActions(),
    this.reviewNotes,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.fontSize,
    this.spanBuilder,
  });

  final GitRepositoryController controller;
  final GitFileActions actions;

  /// Review-note sketch: enables the "Add note" entry on diff lines.
  final GitReviewNotesController? reviewNotes;

  /// Appearance > Code switches for the expanded file's diff. Defaults are the
  /// viewer's own, so a host that does not know the setting renders what it
  /// rendered before.
  final bool showLineNumbers;
  final bool wrapLongLines;

  /// Appearance > Code size for the expanded file's diff; null keeps the
  /// viewer's own.
  final double? fontSize;

  /// Appearance > Code theme for the expanded file's diff; null renders plain
  /// text.
  final ReevDiffSpanBuilder? spanBuilder;

  @override
  State<GitPane> createState() => _GitPaneState();
}

class _GitPaneState extends State<GitPane> {
  String? _expandedPath;
  GitChangeSourceId? _lastSource;

  GitRepositoryController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    c.addListener(_onController);
  }

  @override
  void didUpdateWidget(GitPane old) {
    super.didUpdateWidget(old);
    if (old.controller != c) {
      old.controller.removeListener(_onController);
      c.addListener(_onController);
    }
  }

  @override
  void dispose() {
    c.removeListener(_onController);
    super.dispose();
  }

  void _onController() {
    // GitPane: expandedPath is dropped when the change disappears.
    if (_expandedPath != null &&
        !c.currentDataset.changes.any((e) => e.path == _expandedPath)) {
      _expandedPath = null;
    }
  }

  void _select(GitChangeSourceId id) {
    c.selectSource(id);
    setState(() => _expandedPath = null);
  }

  void _toggle(GitPaneFileChange change) {
    final open = _expandedPath != change.path;
    setState(() => _expandedPath = open ? change.path : null);
    if (open) c.loadDiff(change, c.currentDataset.id);
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    return ColoredBox(
      color: colors.background,
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          if (_lastSource != c.selectedSource) {
            _lastSource = c.selectedSource;
          }
          final changes = c.currentDataset.changes;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _Header(controller: c, strings: strings, onSelect: _select),
              Expanded(
                child: changes.isEmpty
                    ? _Empty(controller: c, strings: strings)
                    : _ChangeList(
                        controller: c,
                        strings: strings,
                        changes: changes,
                        expandedPath: _expandedPath,
                        actions: widget.actions,
                        onToggle: _toggle,
                        reviewNotes: widget.reviewNotes,
                        showLineNumbers: widget.showLineNumbers,
                        wrapLongLines: widget.wrapLongLines,
                        fontSize: widget.fontSize,
                        spanBuilder: widget.spanBuilder,
                      ),
              ),
            ],
          );
        },
      ),
    );
  }
}

class _Header extends StatelessWidget {
  const _Header({
    required this.controller,
    required this.strings,
    required this.onSelect,
  });
  final GitRepositoryController controller;
  final GitStrings strings;
  final ValueChanged<GitChangeSourceId> onSelect;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final current = controller.selectedSource;
    return Padding(
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      child: Row(
        children: [
          Flexible(
            child: GitSourceSelect(
              value: current,
              options: controller.sourceOptions,
              strings: strings,
              onChanged: onSelect,
            ),
          ),
          const SizedBox(width: ReevSpacing.s2),
          Semantics(
            button: true,
            enabled: !controller.loading,
            label: strings.t('git.action.refresh'),
            child: ReevFocusRing(
              child: InkWell(
                borderRadius: context.shape.fullRadius,
                onTap: controller.loading ? null : controller.refresh,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(
                    minHeight: ReevSpacing.minTouchTarget,
                    minWidth: ReevSpacing.minTouchTarget,
                  ),
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 10,
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        controller.loading
                            ? const GitSpinner(size: 14)
                            : Icon(
                                Icons.refresh,
                                size: 16,
                                color: colors.foreground,
                              ),
                        const SizedBox(width: 6),
                        Text(
                          strings.t('git.action.refresh'),
                          style: t.base.copyWith(color: colors.foreground),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// `Select` of the four sources. Mobile presentation: a sheet with a radio
/// list (a desktop popover would be unreachable by touch).
class GitSourceSelect extends StatelessWidget {
  const GitSourceSelect({
    super.key,
    required this.value,
    required this.options,
    required this.strings,
    required this.onChanged,
  });
  final GitChangeSourceId value;
  final List<GitPaneSourceOption> options;
  final GitStrings strings;
  final ValueChanged<GitChangeSourceId> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final label = strings.t(gitSourceMessageId(value));
    return Semantics(
      button: true,
      label: label,
      child: ReevFocusRing(
        child: InkWell(
          borderRadius: context.shape.fullRadius,
          onTap: () async {
            final picked = await showReevSheet<GitChangeSourceId>(
              context: context,
              builder: (ctx) => ReevSheet(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final o in options)
                      _SourceRow(
                        option: o,
                        selected: o.id == value,
                        strings: strings,
                        onTap: o.disabled
                            ? null
                            : () => Navigator.of(ctx).pop(o.id),
                      ),
                  ],
                ),
              ),
            );
            if (picked != null) onChanged(picked);
          },
          child: Container(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s3,
            ),
            decoration: BoxDecoration(
              color: colors.input,
              borderRadius: context.shape.fullRadius,
              border: Border.all(color: colors.inputBorder),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.base.copyWith(color: colors.foreground),
                  ),
                ),
                const SizedBox(width: 6),
                Icon(
                  Icons.keyboard_arrow_down,
                  size: 18,
                  color: colors.foregroundSubtle,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _SourceRow extends StatelessWidget {
  const _SourceRow({
    required this.option,
    required this.selected,
    required this.strings,
    required this.onTap,
  });
  final GitPaneSourceOption option;
  final bool selected;
  final GitStrings strings;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final row = ReevPillRow(
      title: strings.t(gitSourceMessageId(option.id)),
      selected: selected,
      onTap: onTap,
      trailing: Text(
        strings.number(option.count),
        textDirection: TextDirection.ltr,
        style: t.base.copyWith(color: colors.foregroundSubtle),
      ),
    );
    return onTap == null ? Opacity(opacity: 0.5, child: row) : row;
  }
}

class _Empty extends StatelessWidget {
  const _Empty({required this.controller, required this.strings});
  final GitRepositoryController controller;
  final GitStrings strings;

  @override
  Widget build(BuildContext context) {
    // Same precedence as GitPane.emptyStateCopy.
    String title, desc;
    final s = controller.summary;
    if (controller.selectedSource == GitChangeSourceId.lastTurn) {
      title = strings.t('git.empty.lastTurnTitle');
      desc = strings.t('git.empty.lastTurnDescription');
    } else if (controller.loading) {
      title = strings.t('common.loading');
      desc = strings.t('git.loading.description');
    } else if (controller.error != null) {
      title = strings.t('git.error.title');
      desc = strings.t('git.error.description', {'message': controller.error});
    } else if (!s.isGitAvailable) {
      title = strings.t('git.empty.gitUnavailableTitle');
      desc = strings.t('git.empty.gitUnavailableDescription');
    } else if (!s.isRepository) {
      title = strings.t('git.empty.notRepositoryTitle');
      desc = strings.t('git.empty.notRepositoryDescription');
    } else {
      title = strings.t('git.empty.title');
      desc = strings.t('git.empty.description');
    }
    return ReevEmptyState(
      icon: Icons.description_outlined,
      title: title,
      body: desc,
    );
  }
}

class _ChangeList extends StatelessWidget {
  const _ChangeList({
    required this.controller,
    required this.strings,
    required this.changes,
    required this.expandedPath,
    required this.actions,
    required this.onToggle,
    this.reviewNotes,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.fontSize,
    this.spanBuilder,
  });
  final GitRepositoryController controller;
  final GitStrings strings;
  final List<GitPaneFileChange> changes;
  final String? expandedPath;
  final GitFileActions actions;
  final ValueChanged<GitPaneFileChange> onToggle;
  final GitReviewNotesController? reviewNotes;
  final bool showLineNumbers;
  final bool wrapLongLines;
  final double? fontSize;
  final ReevDiffSpanBuilder? spanBuilder;

  Widget _row(BuildContext context, GitPaneFileChange ch, bool expanded) {
    final header = GitChangeHeader(
      change: ch.change,
      expanded: expanded,
      strings: strings,
      actions: actions,
      onTap: () => onToggle(ch),
    );
    final toggle = actions.onStageToggle;
    if (expanded || toggle == null) return header;
    final stage = controller.currentDataset.id != GitChangeSourceId.staged;
    return GitSwipeActionRow(
      id: ch.path,
      label: strings.t(stage ? 'git.mobile.stage' : 'git.mobile.unstage'),
      icon: stage ? Icons.add_circle_outline : Icons.remove_circle_outline,
      onTrigger: () => toggle(ch.change, stage),
      child: header,
    );
  }

  @override
  Widget build(BuildContext context) {
    final sourceId = controller.currentDataset.id;
    final expandedIndex = expandedPath == null
        ? -1
        : changes.indexWhere((c) => c.path == expandedPath);
    final slivers = <Widget>[];
    if (expandedIndex < 0) {
      slivers.add(
        SliverList.builder(
          itemCount: changes.length,
          itemBuilder: (ctx, i) => _row(ctx, changes[i], false),
        ),
      );
    } else {
      final ex = changes[expandedIndex];
      final cached = controller.diffs[gitDiffCacheKey(sourceId, ex.path)];
      final diff = ex.diff ?? cached?.diff;
      final loading = ex.diff == null && (cached == null || cached.loading);
      slivers
        ..add(
          SliverList.builder(
            itemCount: expandedIndex,
            itemBuilder: (ctx, i) => _row(ctx, changes[i], false),
          ),
        )
        ..add(
          SliverMainAxisGroup(
            slivers: [
              SliverPersistentHeader(
                pinned: true,
                delegate: _PinnedHeader(
                  height: gitChangeRowHeight,
                  child: _row(context, ex, true),
                ),
              ),
              SliverToBoxAdapter(
                child: ColoredBox(
                  color: context.colors.background,
                  child: GitDiffBody(
                    diff: diff,
                    loading: loading,
                    strings: strings,
                    notes: reviewNotes,
                    showLineNumbers: showLineNumbers,
                    wrapLongLines: wrapLongLines,
                    fontSize: fontSize,
                    spanBuilder: spanBuilder,
                  ),
                ),
              ),
            ],
          ),
        )
        ..add(
          SliverList.builder(
            itemCount: changes.length - expandedIndex - 1,
            itemBuilder: (ctx, i) =>
                _row(ctx, changes[expandedIndex + 1 + i], false),
          ),
        );
    }
    return CustomScrollView(slivers: slivers);
  }
}

class _PinnedHeader extends SliverPersistentHeaderDelegate {
  _PinnedHeader({required this.height, required this.child});
  final double height;
  final Widget child;
  @override
  double get minExtent => height;
  @override
  double get maxExtent => height;
  @override
  Widget build(BuildContext context, double shrinkOffset, bool overlaps) =>
      child;
  @override
  bool shouldRebuild(_PinnedHeader old) =>
      old.child != child || old.height != height;
}

/// Collapsed row of one changed file: name + dir, +N -N, chevron. Long-press
/// opens the context menu sheet (right-click on desktop).
class GitChangeHeader extends StatelessWidget {
  const GitChangeHeader({
    super.key,
    required this.change,
    required this.expanded,
    required this.strings,
    required this.actions,
    required this.onTap,
  });
  final GitFileChange change;
  final bool expanded;
  final GitStrings strings;
  final GitFileActions actions;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      expanded: expanded,
      child: Material(
        color: expanded ? colors.surfaceHover : colors.background,
        child: ReevFocusRing(
          child: InkWell(
            onTap: onTap,
            onLongPress: () => showGitFileContextMenu(
              context,
              change: change,
              strings: strings,
              actions: actions,
            ),
            onSecondaryTap: () => showGitFileContextMenu(
              context,
              change: change,
              strings: strings,
              actions: actions,
            ),
            child: SizedBox(
              height: gitChangeRowHeight,
              child: Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s3,
                ),
                child: Row(
                  children: [
                    // Counts live in a fixed-width start-side slot (reserved for
                    // the largest case) so the file-name offset never moves.
                    _StatsSlot(change: change, strings: strings),
                    const SizedBox(width: 12),
                    Expanded(
                      child: GitFileLabel(path: change.workspaceRelativePath),
                    ),
                    if (expanded && actions.onOpenFile != null)
                      Semantics(
                        button: true,
                        label: strings.t('git.changeContext.openFile'),
                        child: InkWell(
                          borderRadius: context.shape.lgRadius,
                          onTap: () => actions.onOpenFile!(change),
                          child: SizedBox(
                            width: ReevSpacing.minTouchTarget,
                            height: ReevSpacing.minTouchTarget,
                            child: Icon(
                              Icons.open_in_new,
                              size: 18,
                              color: colors.foregroundSubtle,
                            ),
                          ),
                        ),
                      ),
                    const SizedBox(width: 4),
                    AnimatedRotation(
                      turns: expanded ? 0.5 : 0,
                      duration: context.motion.effective(context.motion.fast),
                      child: Icon(
                        Icons.keyboard_arrow_down,
                        size: 18,
                        color: colors.foregroundSubtle,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

Future<void> showGitFileContextMenu(
  BuildContext context, {
  required GitFileChange change,
  required GitStrings strings,
  required GitFileActions actions,
}) {
  Widget item(
    BuildContext ctx,
    IconData icon,
    String label,
    void Function(GitFileChange)? cb,
  ) {
    // A row with no action is not drawn. A greyed row is still a row that
    // promises something, and on this platform some of these can never act.
    if (cb == null) return const SizedBox.shrink();
    final colors = ctx.colors;
    const enabled = true;
    return Semantics(
      button: true,
      enabled: enabled,
      child: ReevFocusRing(
        child: InkWell(
          onTap: enabled
              ? () {
                  Navigator.of(ctx).pop();
                  cb(change);
                }
              : null,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: 12,
                vertical: 8,
              ),
              child: Row(
                children: [
                  Icon(
                    icon,
                    size: 18,
                    color: enabled
                        ? colors.foreground
                        : colors.foregroundSubtlest,
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Text(
                      label,
                      style: ctx.typography.base.copyWith(
                        color: enabled
                            ? colors.foreground
                            : colors.foregroundSubtlest,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  return showReevSheet<void>(
    context: context,
    builder: (ctx) => ReevSheet(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (actions.onOpenFile != null)
            item(
              ctx,
              Icons.open_in_new,
              strings.t('git.changeContext.openFile'),
              actions.onOpenFile,
            ),
          item(
            ctx,
            Icons.copy_outlined,
            strings.t('fileActions.copyAbsolutePath'),
            actions.copyAbsolutePath,
          ),
          item(
            ctx,
            Icons.copy_outlined,
            strings.t('fileActions.copyRelativePath'),
            actions.copyRelativePath,
          ),
          if (actions.revealInFileTree != null) const ReevDivider(),
          item(
            ctx,
            Icons.account_tree_outlined,
            strings.t('git.changeContext.revealInFileTree'),
            actions.revealInFileTree,
          ),
        ],
      ),
    ),
  );
}

class _StatsSlot extends StatelessWidget {
  const _StatsSlot({required this.change, required this.strings});
  final GitFileChange change;
  final GitStrings strings;

  @override
  Widget build(BuildContext context) {
    final style = context.typography.base;
    final tp = TextPainter(
      text: TextSpan(text: '+9999 -9999', style: style),
      textDirection: TextDirection.ltr,
      textScaler: MediaQuery.textScalerOf(context),
    )..layout();
    final w = tp.width + 6;
    final maxW = MediaQuery.sizeOf(context).width * 0.4;
    return SizedBox(
      width: w < maxW ? w : maxW,
      child: Align(
        alignment: AlignmentDirectional.centerStart,
        child: FittedBox(
          fit: BoxFit.scaleDown,
          alignment: AlignmentDirectional.centerStart,
          child: GitStats(
            added: change.added,
            removed: change.removed,
            strings: strings,
            mono: false,
          ),
        ),
      ),
    );
  }
}
