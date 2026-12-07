import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../controllers.dart';
import '../display.dart';
import '../git_service.dart';
import '../strings.dart';
import 'branch_switcher.dart';
import 'common.dart';

/// Header "Commit or push" capsule. Owns the commit and push dialogs and
/// opens them as routes when [controller] says so (GitActionMenu).
class GitActionButton extends StatefulWidget {
  const GitActionButton({
    super.key,
    required this.controller,
    required this.service,
    required this.workspacePath,
    required this.onRefreshGit,
    this.iconOnly = false,
    this.statusRow = false,
  });

  final GitActionController controller;
  final GitService service;
  final String workspacePath;
  final VoidCallback onRefreshGit;

  /// `triggerIconOnly`: compact headers hide the label.
  final bool iconOnly;

  /// `triggerLayout: "status-row"`: borderless full-width row.
  final bool statusRow;

  @override
  State<GitActionButton> createState() => _GitActionButtonState();
}

class _GitActionButtonState extends State<GitActionButton> {
  bool _commitShown = false;
  bool _pushShown = false;

  GitActionController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    c.addListener(_sync);
  }

  @override
  void didUpdateWidget(GitActionButton old) {
    super.didUpdateWidget(old);
    if (old.controller != c) {
      old.controller.removeListener(_sync);
      c.addListener(_sync);
    }
  }

  @override
  void dispose() {
    c.removeListener(_sync);
    super.dispose();
  }

  void _sync() {
    if (!mounted) return;
    if (c.commitDialogOpen && !_commitShown) {
      _commitShown = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        showReevDialog<void>(
          context: context,
          builder: (_) => GitCommitDialog(
            controller: c,
            service: widget.service,
            workspacePath: widget.workspacePath,
          ),
        ).then((_) {
          _commitShown = false;
          if (c.commitDialogOpen) c.closeCommitDialog();
        });
      });
    }
    if (c.pushDialogOpen && !_pushShown) {
      _pushShown = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        showReevDialog<void>(
          context: context,
          builder: (_) => GitPushDialog(controller: c),
        ).then((_) {
          _pushShown = false;
          if (c.pushDialogOpen) c.closePushDialog();
        });
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return ListenableBuilder(
      listenable: c,
      builder: (context, _) {
        final disabled = c.primaryDisabled;
        final pending = c.triggerPending;
        final push = c.primaryAction == GitActionPrimary.push;
        final label = strings.t('git.actionMenu.trigger');
        final fg = disabled ? colors.foregroundSubtlest : colors.foreground;
        return Semantics(
          button: true,
          enabled: !disabled,
          label: label,
          child: ReevFocusRing(
            child: InkWell(
              borderRadius: context.shape.fullRadius,
              onTap: disabled ? null : c.primaryPressed,
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                  minWidth: ReevSpacing.minTouchTarget,
                  maxWidth: widget.statusRow ? double.infinity : 220,
                ),
                child: Center(
                  // Shrink-wrap the trigger: a bare Center fills the 220px
                  // max width, so a compact header (iconOnly) still measured
                  // 220px and starved the branch trigger beside it.
                  widthFactor: 1,
                  child: Container(
                    height: 32,
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 8,
                    ),
                    decoration: BoxDecoration(
                      color: widget.statusRow ? null : colors.input,
                      borderRadius: context.shape.fullRadius,
                      border: widget.statusRow
                          ? null
                          : Border.all(color: colors.border),
                    ),
                    child: Row(
                      mainAxisSize: widget.statusRow
                          ? MainAxisSize.max
                          : MainAxisSize.min,
                      children: [
                        pending
                            ? const GitSpinner()
                            : Icon(
                                push
                                    ? Icons.arrow_upward
                                    : Icons.commit_outlined,
                                size: 18,
                                color: fg,
                              ),
                        if (!widget.iconOnly) ...[
                          const SizedBox(width: 6),
                          Flexible(
                            child: Text(
                              label,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.base.copyWith(color: fg),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

/// Header capsule: git icon + "+N -N". Tapping opens/closes the Git pane.
class GitHeaderCapsule extends StatelessWidget {
  const GitHeaderCapsule({
    super.key,
    required this.controller,
    required this.onPressed,
    this.active = false,
  });
  final GitRepositoryController controller;
  final VoidCallback onPressed;
  final bool active;

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final tot = controller.headerTotals;
        final show = tot.added > 0 || tot.removed > 0;
        return Semantics(
          button: true,
          selected: active,
          label: 'Git',
          child: ReevFocusRing(
            child: InkWell(
              borderRadius: context.shape.fullRadius,
              onTap: onPressed,
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                  minWidth: ReevSpacing.minTouchTarget,
                ),
                child: Center(
                  child: Container(
                    height: 32,
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: 8,
                    ),
                    decoration: BoxDecoration(
                      color: active ? colors.selected : colors.input,
                      borderRadius: context.shape.fullRadius,
                      border: Border.all(color: colors.border),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          Icons.account_tree_outlined,
                          size: 18,
                          color: colors.foreground,
                        ),
                        if (show) ...[
                          const SizedBox(width: 6),
                          GitStats(
                            added: tot.added,
                            removed: tot.removed,
                            strings: strings,
                            mono: false,
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

// ---------------------------------------------------------------- commit

class GitCommitDialog extends StatefulWidget {
  const GitCommitDialog({
    super.key,
    required this.controller,
    required this.service,
    required this.workspacePath,
  });
  final GitActionController controller;
  final GitService service;
  final String workspacePath;

  @override
  State<GitCommitDialog> createState() => _GitCommitDialogState();
}

class _GitCommitDialogState extends State<GitCommitDialog> {
  late final TextEditingController _text;
  int _tick = 0;
  bool _popped = false;

  GitActionController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    _text = TextEditingController(text: c.commitMessage);
    _tick = c.messageGeneratedTick;
    c.addListener(_onChange);
  }

  @override
  void dispose() {
    c.removeListener(_onChange);
    _text.dispose();
    super.dispose();
  }

  void _onChange() {
    if (_tick != c.messageGeneratedTick ||
        c.commitMessage.isEmpty && _text.text.isNotEmpty) {
      _tick = c.messageGeneratedTick;
      _text.value = TextEditingValue(
        text: c.commitMessage,
        selection: TextSelection.collapsed(offset: c.commitMessage.length),
      );
    }
    if (!c.commitDialogOpen && !_popped && mounted) {
      _popped = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && (ModalRoute.of(context)?.isCurrent ?? false)) {
          Navigator.of(context).pop();
        }
      });
    }
  }

  bool _actionDisabled(GitCommitActionId id, GitCommitDialogState st) {
    final pending = c.mutationPending || c.generationPending;
    final hasIdentity = hasGitCommitIdentity(st.identity);
    final commitDisabled =
        pending ||
        st.stagePaths(c.includeUnstaged).isEmpty ||
        (!hasIdentity && st.identity != null);
    return switch (id) {
      GitCommitActionId.commit ||
      GitCommitActionId.commitAndPush => commitDisabled,
      GitCommitActionId.push => pending || !c.pushEnabled,
    };
  }

  void _run(GitCommitActionId id) {
    switch (id) {
      case GitCommitActionId.commit:
        c.commitAction();
      case GitCommitActionId.commitAndPush:
        c.commitAction(pushAfterCommit: true);
      case GitCommitActionId.push:
        c.pushOnly();
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    c.strings = strings;
    return GitDialog(
      maxWidth: 448,
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final st = c.commitState;
          if (c.commitDialogLoading || st == null) {
            return SizedBox(
              height: 224,
              child: Center(
                child: Semantics(
                  label: strings.t('common.loading'),
                  child: const GitSpinner(size: 20),
                ),
              ),
            );
          }
          return _body(context, strings, st);
        },
      ),
    );
  }

  Widget _body(
    BuildContext context,
    GitStrings strings,
    GitCommitDialogState st,
  ) {
    final colors = context.colors;
    final t = context.typography;
    final pending = c.mutationPending || c.generationPending;
    final hasIdentity = hasGitCommitIdentity(st.identity);
    final selected = st.files(c.includeUnstaged);
    final dirtyCount = st.stagePaths(true).length;
    final totals = getGitBranchCommitTotals(selected);
    final displayAdded = st.activeTaskChangeSummary?.added ?? totals.totalAdded;
    final displayRemoved =
        st.activeTaskChangeSummary?.removed ?? totals.totalRemoved;
    final hasSelected = st.stagePaths(c.includeUnstaged).isNotEmpty;
    final hasUnstaged = st.unstagedFiles.isNotEmpty;
    final generateDisabled =
        pending || !hasSelected || (!hasIdentity && st.identity != null);
    final messageReady = c.commitMessage.trim().isNotEmpty;
    final genLabel = strings.t(
      messageReady
          ? 'git.actionMenu.commitDialog.regenerate'
          : 'git.actionMenu.commitDialog.generate',
    );

    final actions = <(GitCommitActionId, IconData, String)>[
      (
        GitCommitActionId.commit,
        Icons.commit_outlined,
        strings.t('git.actionMenu.commitDialog.action.commit'),
      ),
      (
        GitCommitActionId.commitAndPush,
        Icons.cloud_upload_outlined,
        strings.t('git.actionMenu.commitDialog.action.commitAndPush'),
      ),
      (
        GitCommitActionId.push,
        Icons.cloud_upload_outlined,
        strings.t('git.actionMenu.push'),
      ),
    ];

    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.enter, control: true): () {
          if (!_actionDisabled(c.selectedAction, st)) _run(c.selectedAction);
        },
        const SingleActivator(LogicalKeyboardKey.enter, meta: true): () {
          if (!_actionDisabled(c.selectedAction, st)) _run(c.selectedAction);
        },
      },
      child: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: 16,
                vertical: 4,
              ),
              child: Row(
                children: [
                  Flexible(
                    child: GitBranchSwitcher(
                      service: widget.service,
                      workspacePath: widget.workspacePath,
                      summary: st.summary,
                      dirtyFileCount: dirtyCount,
                      onRefreshGit: _refreshAfterBranchChange,
                      showFooterActions: false,
                      // Reference GitActionMenu.tsx:416 @82a618d4 branchListClassName="max-h-56".
                      branchListMaxHeight: 224,
                    ),
                  ),
                  const SizedBox(width: 12),
                  GitStats(
                    added: displayAdded,
                    removed: displayRemoved,
                    strings: strings,
                  ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                ReevSpacing.s4,
                0,
                ReevSpacing.s4,
                ReevSpacing.s2,
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 112),
                child: Stack(
                  children: [
                    TextField(
                      controller: _text,
                      textDirection: gitFirstStrongDirection(
                        _text.text,
                        fallback: Directionality.of(context),
                      ),
                      enabled: !pending,
                      minLines: 4,
                      maxLines: 8,
                      onChanged: (v) {
                        c.setCommitMessage(v);
                        setState(() {});
                      },
                      style: t.base.copyWith(
                        color: colors.foreground,
                        fontWeight: FontWeight.w500,
                      ),
                      decoration: InputDecoration(
                        isDense: true,
                        border: InputBorder.none,
                        hintText: strings.t(
                          'git.actionMenu.commitDialog.messagePlaceholder',
                        ),
                        hintStyle: t.base.copyWith(
                          color: colors.foregroundSubtle,
                        ),
                        contentPadding: const EdgeInsetsDirectional.only(
                          top: 8,
                          bottom: 8,
                          end: 44,
                        ),
                      ),
                    ),
                    PositionedDirectional(
                      end: 0,
                      top: 0,
                      child: Semantics(
                        button: true,
                        enabled: !generateDisabled,
                        label: genLabel,
                        child: ReevFocusRing(
                          child: InkWell(
                            borderRadius: context.shape.lgRadius,
                            onTap: generateDisabled ? null : c.generateMessage,
                            child: SizedBox(
                              width: ReevSpacing.minTouchTarget,
                              height: ReevSpacing.minTouchTarget,
                              child: Center(
                                child: c.generationPending
                                    ? const GitSpinner()
                                    : Icon(
                                        Icons.auto_awesome_outlined,
                                        size: 18,
                                        color: generateDisabled
                                            ? colors.foregroundSubtlest
                                            : colors.foregroundSubtle,
                                      ),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                10,
                0,
                10,
                ReevSpacing.s2,
              ),
              child: Semantics(
                checked: c.includeUnstaged,
                enabled: !(pending || !hasUnstaged),
                child: ReevFocusRing(
                  child: InkWell(
                    borderRadius: context.shape.lgRadius,
                    onTap: (pending || !hasUnstaged)
                        ? null
                        : () => c.setIncludeUnstaged(!c.includeUnstaged),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(
                        minHeight: ReevSpacing.minTouchTarget,
                      ),
                      child: Padding(
                        padding: const EdgeInsetsDirectional.symmetric(
                          horizontal: 8,
                        ),
                        child: Row(
                          children: [
                            _CheckGlyph(checked: c.includeUnstaged),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                strings.t(
                                  'git.actionMenu.commitDialog.includeUnstaged',
                                ),
                                style: t.base.copyWith(
                                  color: (pending || !hasUnstaged)
                                      ? colors.foregroundSubtle
                                      : colors.foreground,
                                  fontWeight: FontWeight.w500,
                                ),
                              ),
                            ),
                            const SizedBox(width: 8),
                            Text(
                              strings.t(
                                'git.actionMenu.commitDialog.changesValue',
                                {'files': strings.files(totals.fileCount)},
                              ),
                              style: t.base.copyWith(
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
            ),
            DecoratedBox(
              decoration: BoxDecoration(
                border: Border(
                  top: BorderSide(color: colors.border.withValues(alpha: 0.5)),
                ),
              ),
              child: Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: 10,
                  vertical: 8,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (!hasIdentity)
                      Padding(
                        padding: const EdgeInsetsDirectional.only(
                          bottom: ReevSpacing.s1,
                        ),
                        child: GitNotice(
                          message: strings.t(
                            'git.actionMenu.commitDialog.identityMissing',
                          ),
                        ),
                      ),
                    if (c.commitError != null)
                      Padding(
                        padding: const EdgeInsetsDirectional.symmetric(
                          horizontal: 12,
                          vertical: 6,
                        ),
                        child: Text(
                          c.commitError!,
                          style: t.base.copyWith(
                            color: reevLegibleOn(
                              colors.destructive,
                              colors.surface,
                              colors.foreground,
                            ),
                          ),
                        ),
                      ),
                    for (final a in actions)
                      _ActionRow(
                        icon: a.$2,
                        label: a.$3,
                        disabled: _actionDisabled(a.$1, st),
                        loading:
                            c.mutationPending && a.$1 != GitCommitActionId.push,
                        selected: c.selectedAction == a.$1,
                        shortcut: c.selectedAction == a.$1
                            ? 'Ctrl+Enter'
                            : null,
                        onTap: () {
                          c.selectAction(a.$1);
                          if (!_actionDisabled(a.$1, st)) _run(a.$1);
                        },
                      ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  void _refreshAfterBranchChange() {
    c.onRefreshGit();
    c.loadCommitDialogState(resetMessage: true);
  }
}

class _CheckGlyph extends StatelessWidget {
  const _CheckGlyph({required this.checked});
  final bool checked;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      width: 18,
      height: 18,
      decoration: BoxDecoration(
        color: checked ? colors.primary : colors.background,
        borderRadius: context.shape.smRadius,
        border: Border.all(color: checked ? colors.primary : colors.border),
      ),
      child: checked
          ? Icon(Icons.check, size: 14, color: colors.primaryForeground)
          : null,
    );
  }
}

class _ActionRow extends StatelessWidget {
  const _ActionRow({
    required this.icon,
    required this.label,
    required this.disabled,
    required this.loading,
    required this.selected,
    required this.onTap,
    this.shortcut,
  });
  final IconData icon;
  final String label;
  final bool disabled;
  final bool loading;
  final bool selected;
  final String? shortcut;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final row = ReevPillRow(
      title: label,
      selected: selected,
      onTap: disabled ? null : onTap,
      leading: loading ? const GitSpinner() : Icon(icon),
      trailing: shortcut == null
          ? null
          : Text(
              shortcut!,
              textDirection: TextDirection.ltr,
              style: t.sm.copyWith(color: colors.foregroundSubtle),
            ),
    );
    return disabled ? Opacity(opacity: 0.5, child: row) : row;
  }
}

// ---------------------------------------------------------------- push

class GitPushDialog extends StatefulWidget {
  const GitPushDialog({super.key, required this.controller});
  final GitActionController controller;

  @override
  State<GitPushDialog> createState() => _GitPushDialogState();
}

class _GitPushDialogState extends State<GitPushDialog> {
  bool _copied = false;
  bool _popped = false;
  GitActionController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    c.addListener(_onChange);
  }

  @override
  void dispose() {
    c.removeListener(_onChange);
    super.dispose();
  }

  void _onChange() {
    if (!c.pushDialogOpen && !_popped && mounted) {
      _popped = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && (ModalRoute.of(context)?.isCurrent ?? false)) {
          Navigator.of(context).pop();
        }
      });
    }
  }

  Future<void> _copy(String text) async {
    try {
      await Clipboard.setData(ClipboardData(text: text));
    } catch (e) {
      if (mounted) {
        showGitToast(
          context,
          GitStrings.of(context).t(
            'git.actionMenu.pushDialog.error.copyFailed',
            {'error': e.toString()},
          ),
        );
      }
      return;
    }
    if (!mounted) return;
    setState(() => _copied = true);
    await Future<void>.delayed(
      const Duration(milliseconds: 1500), // token-ok: copy feedback delay
    );
    if (mounted) setState(() => _copied = false);
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    c.strings = strings;
    final colors = context.colors;
    final t = context.typography;
    return GitDialog(
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final s = c.summary;
          final error = c.pushError;
          final tracked = s.trackingBranchName != null;
          return SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                GitDialogHeader(
                  title: strings.t('git.actionMenu.pushDialog.title'),
                  description: strings.t(
                    tracked
                        ? 'git.actionMenu.pushDialog.description.tracked'
                        : 'git.actionMenu.pushDialog.description.untracked',
                  ),
                ),
                Padding(
                  padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (error == null) ...[
                        GitPanel(
                          child: Column(
                            children: [
                              GitLabelValueRow(
                                label: strings.t(
                                  'git.actionMenu.pushDialog.currentBranchLabel',
                                ),
                                value: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Icon(
                                      Icons.call_split,
                                      size: 16,
                                      color: colors.foregroundSubtle,
                                    ),
                                    const SizedBox(width: 8),
                                    Flexible(
                                      child: GitCode(
                                        c.currentBranchLabel,
                                        style: const TextStyle(
                                          fontWeight: FontWeight.w600,
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                              GitLabelValueRow(
                                border: true,
                                label: strings.t(
                                  'git.actionMenu.pushDialog.upstreamLabel',
                                ),
                                value: tracked
                                    ? GitCode(
                                        s.trackingBranchName!,
                                        style: TextStyle(
                                          color: colors.foregroundSubtle,
                                        ),
                                      )
                                    : Text(
                                        strings.t(
                                          'git.actionMenu.pushDialog.upstreamPending',
                                        ),
                                        textAlign: TextAlign.end,
                                        style: t.base.copyWith(
                                          color: colors.foregroundSubtle,
                                        ),
                                      ),
                              ),
                              GitLabelValueRow(
                                border: true,
                                label: strings.t(
                                  'git.actionMenu.pushDialog.aheadBehindLabel',
                                ),
                                value: Text(
                                  strings.t(
                                    'git.actionMenu.pushDialog.aheadBehindValue',
                                    {
                                      'ahead': strings.number(s.ahead),
                                      'behind': strings.number(s.behind),
                                    },
                                  ),
                                  textAlign: TextAlign.end,
                                  style: t.base.copyWith(
                                    color: colors.foregroundSubtle,
                                  ),
                                ),
                              ),
                              GitLabelValueRow(
                                border: true,
                                label: strings.t(
                                  'git.actionMenu.pushDialog.pushLabel',
                                ),
                                value: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Icon(
                                      Icons.arrow_upward,
                                      size: 16,
                                      color: colors.foregroundSubtle,
                                    ),
                                    const SizedBox(width: 8),
                                    Text(
                                      strings.t(
                                        'git.actionMenu.pushDialog.pushValue',
                                      ),
                                      style: t.base.copyWith(
                                        color: colors.foregroundSubtle,
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(height: 20),
                      ],
                      if (!c.pushEnabled) ...[
                        GitNotice(
                          message: strings.t(
                            'git.actionMenu.pushDialog.upToDate',
                          ),
                        ),
                        const SizedBox(height: 20),
                      ],
                      if (error != null) ...[
                        GitNotice(
                          message: strings.t(
                            'git.actionMenu.pushDialog.error.summary',
                          ),
                        ),
                        const SizedBox(height: 20),
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                strings.t(
                                  'git.actionMenu.pushDialog.error.detailsLabel',
                                ),
                                style: t.base.copyWith(
                                  color: colors.foreground,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                            InkWell(
                              borderRadius: context.shape.mdRadius,
                              onTap: () => _copy(error),
                              child: ConstrainedBox(
                                constraints: const BoxConstraints(
                                  minHeight: ReevSpacing.minTouchTarget,
                                  minWidth: ReevSpacing.minTouchTarget,
                                ),
                                child: Padding(
                                  padding:
                                      const EdgeInsetsDirectional.symmetric(
                                        horizontal: 8,
                                      ),
                                  child: Center(
                                    child: Text(
                                      strings.t(
                                        _copied
                                            ? 'git.actionMenu.pushDialog.error.copy.copied'
                                            : 'git.actionMenu.pushDialog.error.copy',
                                      ),
                                      style: t.base.copyWith(
                                        color: colors.foregroundSubtle,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        Container(
                          constraints: const BoxConstraints(minHeight: 120),
                          padding: const EdgeInsetsDirectional.all(
                            ReevSpacing.s3,
                          ),
                          decoration: BoxDecoration(
                            color: colors.background.withValues(alpha: 0.5),
                            borderRadius: context.shape.lgRadius,
                            border: Border.all(color: colors.inputBorder),
                          ),
                          child: SelectableText(
                            error,
                            textDirection: TextDirection.ltr,
                            style: t.base.copyWith(color: colors.foreground),
                          ),
                        ),
                      ],
                      GitFooter(
                        children: [
                          if (error != null)
                            ReevButton(
                              label: strings.t('common.close'),
                              onPressed: c.mutationPending
                                  ? null
                                  : c.closePushDialog,
                            )
                          else ...[
                            ReevButton(
                              label: strings.t('common.cancel'),
                              variant: ReevButtonVariant.secondary,
                              onPressed: c.mutationPending
                                  ? null
                                  : c.closePushDialog,
                            ),
                            ReevButton(
                              label: strings.t(
                                'git.actionMenu.pushDialog.confirm',
                              ),
                              icon: c.mutationPending
                                  ? const GitSpinner()
                                  : null,
                              onPressed: (c.mutationPending || !c.pushEnabled)
                                  ? null
                                  : c.submitPush,
                            ),
                          ],
                        ],
                      ),
                    ],
                  ),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}
