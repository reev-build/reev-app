import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../controllers.dart';
import '../display.dart';
import '../git_service.dart';
import '../models.dart';
import '../strings.dart';
import '../worktree.dart';
import 'common.dart';

/// Header branch trigger + picker + create / switch-assist dialogs.
/// Picker is a bottom sheet on compact widths and a dialog-style popover
/// otherwise (documented deviation: no anchored popover).
class GitBranchSwitcher extends StatefulWidget {
  const GitBranchSwitcher({
    super.key,
    required this.service,
    required this.workspacePath,
    required this.summary,
    required this.dirtyFileCount,
    required this.onRefreshGit,
    this.showFooterActions = true,
    this.onOpenGraph,
    this.branchListMaxHeight = 288,
  });
  final GitService service;
  final String workspacePath;
  final GitRepositorySummary summary;
  final int dirtyFileCount;
  final VoidCallback onRefreshGit;
  final bool showFooterActions;
  final VoidCallback? onOpenGraph;

  /// Branch list cap. Reference: `max-h-72` (288) standalone; the action
  /// menu passes `max-h-56` (224) through branchListClassName.
  final double branchListMaxHeight;

  @override
  State<GitBranchSwitcher> createState() => _GitBranchSwitcherState();
}

class _GitBranchSwitcherState extends State<GitBranchSwitcher> {
  GitBranchSwitcherController? _c;
  bool _pickerShown = false, _createShown = false, _assistShown = false;

  GitBranchSwitcherController get c => _c!;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_c == null) {
      _c = GitBranchSwitcherController(
        service: widget.service,
        workspacePath: widget.workspacePath,
        strings: GitStrings.of(context),
        onRefreshGit: widget.onRefreshGit,
        toast: (m) => showGitToast(context, m),
      )..addListener(_sync);
    } else {
      c.strings = GitStrings.of(context);
    }
  }

  @override
  void dispose() {
    c.removeListener(_sync);
    c.dispose();
    super.dispose();
  }

  void _show(
    Widget Function(BuildContext) b, {
    required bool sheet,
    required VoidCallback done,
  }) {
    WidgetBuilder builder = b;
    final f = sheet
        ? showReevSheet<void>(context: context, builder: builder)
        : showReevDialog<void>(context: context, builder: builder);
    f.then((_) => done());
  }

  void _sync() {
    if (!mounted) return;
    final compact = ReevLayout.isCompact(context);
    if (c.open && !_pickerShown) {
      _pickerShown = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        _show(
          (_) => _Picker(
            controller: c,
            summary: widget.summary,
            dirty: widget.dirtyFileCount,
            showFooter: widget.showFooterActions,
            onOpenGraph: widget.onOpenGraph,
            sheet: compact,
            listMaxHeight: widget.branchListMaxHeight,
          ),
          sheet: compact,
          done: () {
            _pickerShown = false;
            if (c.open) c.setOpen(false);
          },
        );
      });
    }
    if (!c.open && _pickerShown) {
      _pickerShown = false;
      if (Navigator.of(context).canPop()) Navigator.of(context).pop();
    }
    if (c.createDialogOpen && !_createShown) {
      _createShown = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        _show(
          (_) => GitBranchCreateDialog(controller: c),
          sheet: false,
          done: () {
            _createShown = false;
            if (c.createDialogOpen) c.setCreateDialogOpen(false);
          },
        );
      });
    }
    if (c.assistStep != null && !_assistShown) {
      _assistShown = true;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        _show(
          (_) => GitBranchAssistDialog(controller: c),
          sheet: false,
          done: () {
            _assistShown = false;
            if (c.assistStep != null) c.resetAssist();
          },
        );
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final label = resolveGitBranchTriggerLabel(
      headRefType: widget.summary.headRefType,
      currentBranchName: widget.summary.branchName,
      detachedLabel: strings.t('git.branchSwitcher.label'),
      fallbackLabel: strings.t('git.branchSwitcher.label'),
    );
    return Semantics(
      button: true,
      label: strings.t('git.branchSwitcher.trigger.ariaLabel', {
        'branch': label,
      }),
      child: ReevFocusRing(
        child: InkWell(
          borderRadius: context.shape.lgRadius,
          onTap: () => c.setOpen(true),
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s2,
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(
                    Icons.call_split,
                    size: 16,
                    color: colors.foregroundSubtle,
                  ),
                  const SizedBox(width: 6),
                  Flexible(
                    child: GitCode(
                      label,
                      style: t.base.copyWith(fontWeight: FontWeight.w500),
                      maxLines: 1,
                    ),
                  ),
                  const SizedBox(width: 4),
                  Icon(
                    Icons.expand_more,
                    size: 16,
                    color: colors.foregroundSubtle,
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Picker extends StatefulWidget {
  const _Picker({
    required this.controller,
    required this.summary,
    required this.dirty,
    required this.showFooter,
    required this.onOpenGraph,
    required this.sheet,
    required this.listMaxHeight,
  });
  final double listMaxHeight;
  final GitBranchSwitcherController controller;
  final GitRepositorySummary summary;
  final int dirty;
  final bool showFooter, sheet;
  final VoidCallback? onOpenGraph;
  @override
  State<_Picker> createState() => _PickerState();
}

class _PickerState extends State<_Picker> {
  String _q = '';

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final c = widget.controller;
    final body = ListenableBuilder(
      listenable: c,
      builder: (context, _) {
        final all = c.branchesResult?.branches ?? const <GitLocalBranch>[];
        final list = all
            .where((b) => matchesGitBranchSearch(b.name, _q))
            .toList();
        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                ReevSpacing.s3,
                ReevSpacing.s3,
                ReevSpacing.s3,
                ReevSpacing.s1,
              ),
              child: TextField(
                autocorrect: false,
                enableSuggestions: false,
                textInputAction: TextInputAction.search,
                onChanged: (v) => setState(() => _q = v),
                style: t.base.copyWith(color: colors.foreground),
                decoration: InputDecoration(
                  isDense: true,
                  constraints: const BoxConstraints(
                    minHeight: ReevSpacing.minTouchTarget,
                  ),
                  labelText: strings.t('git.branchSwitcher.searchPlaceholder'),
                  floatingLabelBehavior: FloatingLabelBehavior.never,
                  prefixIcon: Icon(
                    Icons.search,
                    size: 18,
                    color: colors.foregroundSubtle,
                  ),
                  hintText: strings.t('git.branchSwitcher.searchPlaceholder'),
                  border: InputBorder.none,
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                ReevSpacing.s4,
                ReevSpacing.s2,
                ReevSpacing.s4,
                ReevSpacing.s1,
              ),
              child: Text(
                strings.t('git.branchSwitcher.section.branches'),
                style: t.sm.copyWith(color: colors.foregroundSubtle),
              ),
            ),
            Flexible(
              child: c.loadingBranches && all.isEmpty
                  ? const Padding(
                      padding: EdgeInsets.all(ReevSpacing.s6),
                      child: Center(child: GitSpinner(size: 20)),
                    )
                  : list.isEmpty
                  ? Padding(
                      padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
                      child: Center(
                        child: Text(
                          strings.t('git.branchSwitcher.empty'),
                          style: t.base.copyWith(
                            color: colors.foregroundSubtle,
                          ),
                        ),
                      ),
                    )
                  // Reference GitBranchSwitcher: CommandList max-h-72 (288 default).
                  : ConstrainedBox(
                      constraints: BoxConstraints(maxHeight: widget.listMaxHeight),
                      child: ReevLazyShrinkList.builder(
                        minItemExtent: ReevPill.hitHeight,
                        itemCount: list.length,
                        itemBuilder: (context, i) {
                          final b = list[i];
                          return ReevPillRow(
                            title: '\u2066${b.name}\u2069',
                            selected: b.isCurrent,
                            onTap: c.mutationPending
                                ? null
                                : () => c.switchBranch(b.name),
                            trailing: b.isCurrent
                                ? const Icon(Icons.check)
                                : null,
                            subtitle: b.isCurrent && widget.dirty > 0
                                ? strings.t('git.branchSwitcher.currentDirty', {
                                    'files': strings.files(widget.dirty),
                                  })
                                : null,
                          );
                        },
                      ),
                    ),
            ),
            if (widget.showFooter) ...[
              ReevDivider(),
              _FooterAction(
                icon: Icons.add,
                label: strings.t('git.branchSwitcher.createAction'),
                onTap: () {
                  c.setOpen(false);
                  c.setCreateDialogOpen(true);
                },
              ),
              if (widget.onOpenGraph != null)
                _FooterAction(
                  icon: Icons.account_tree_outlined,
                  label: strings.t('gitGraph.menuAction'),
                  onTap: () {
                    c.setOpen(false);
                    widget.onOpenGraph!();
                  },
                ),
            ],
          ],
        );
      },
    );
    if (widget.sheet) return ReevSheet(child: body);
    return GitDialog(maxWidth: 360, child: body);
  }
}

class _FooterAction extends StatelessWidget {
  const _FooterAction({
    required this.icon,
    required this.label,
    required this.onTap,
  });
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      label: label,
      excludeSemantics: true,
      child: ReevFocusRing(
        child: InkWell(
          onTap: onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s4,
              ),
              child: Row(
                children: [
                  Icon(icon, size: 18, color: colors.foregroundSubtle),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      label,
                      style: context.typography.base.copyWith(
                        color: colors.foreground,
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
}

class GitBranchCreateDialog extends StatelessWidget {
  const GitBranchCreateDialog({super.key, required this.controller});
  final GitBranchSwitcherController controller;
  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final c = controller;
    return ListenableBuilder(
      listenable: c,
      builder: (context, _) {
        if (!c.createDialogOpen && Navigator.of(context).canPop()) {
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (context.mounted &&
                (ModalRoute.of(context)?.isCurrent ?? false)) {
              Navigator.of(context).pop();
            }
          });
        }
        final name = c.createBranchName.trim();
        final nameOk = GitWorktreeController.validBranch(name);
        return GitDialog(
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                GitDialogHeader(
                  title: strings.t('git.branchSwitcher.createDialog.title'),
                  description: strings.t(
                    'git.branchSwitcher.createDialog.description',
                  ),
                ),
                Padding(
                  padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        strings.t('git.branchSwitcher.createDialog.nameLabel'),
                        style: t.base.copyWith(
                          fontWeight: FontWeight.w600,
                          color: colors.foreground,
                        ),
                      ),
                      const SizedBox(height: 8),
                      TextField(
                        autofocus: true,
                        autocorrect: false,
                        enableSuggestions: false,
                        textDirection: TextDirection.ltr,
                        onChanged: c.setCreateBranchName,
                        onSubmitted: (_) {
                          if (nameOk && !c.mutationPending) {
                            c.createBranchAndSwitch();
                          }
                        },
                        style: t.monoBase.copyWith(color: colors.foreground),
                        decoration: InputDecoration(
                          hintText: strings.t(
                            'git.branchSwitcher.createDialog.placeholder',
                          ),
                          errorText: name.isNotEmpty && !nameOk
                              ? strings.t(
                                  'git.branchSwitcher.error.invalidBranchName',
                                )
                              : null,
                          border: OutlineInputBorder(
                            borderRadius: context.shape.lgRadius,
                            borderSide: BorderSide(color: colors.inputBorder),
                          ),
                        ),
                      ),
                      const SizedBox(height: 8),
                      Text(
                        strings.t('git.branchSwitcher.createDialog.helper'),
                        style: t.sm.copyWith(color: colors.foregroundSubtle),
                      ),
                      GitFooter(
                        children: [
                          ReevButton(
                            label: strings.t('common.cancel'),
                            variant: ReevButtonVariant.secondary,
                            onPressed: c.mutationPending
                                ? null
                                : () => c.setCreateDialogOpen(false),
                          ),
                          ReevButton(
                            label: strings.t(
                              'git.branchSwitcher.createDialog.confirm',
                            ),
                            icon: c.mutationPending ? const GitSpinner() : null,
                            onPressed: (!nameOk || c.mutationPending)
                                ? null
                                : c.createBranchAndSwitch,
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Switch-assist: "blocked" (explains, offers commit) and "commit" steps.
class GitBranchAssistDialog extends StatefulWidget {
  const GitBranchAssistDialog({super.key, required this.controller});
  final GitBranchSwitcherController controller;
  @override
  State<GitBranchAssistDialog> createState() => _AssistState();
}

class _AssistState extends State<GitBranchAssistDialog> {
  late final TextEditingController _text = TextEditingController(
    text: widget.controller.commitMessage,
  );
  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final c = widget.controller;
    return ListenableBuilder(
      listenable: c,
      builder: (context, _) {
        final st = c.assistState;
        final step = c.assistStep;
        if (st == null || step == null) {
          WidgetBuilder? _;
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (context.mounted &&
                (ModalRoute.of(context)?.isCurrent ?? false)) {
              Navigator.of(context).pop();
            }
          });
          return const SizedBox.shrink();
        }
        final blocked = step == GitBranchSwitchAssistStep.blocked;
        final hasIdentity = hasGitCommitIdentity(st.identity);
        return GitDialog(
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                GitDialogHeader(
                  title: strings.t(
                    blocked
                        ? 'git.branchSwitcher.blockedDialog.title'
                        : 'git.branchSwitcher.commitDialog.title',
                  ),
                  description: blocked
                      ? strings.t(
                          'git.branchSwitcher.blockedDialog.description.tracked',
                          {'target': st.targetBranchName},
                        )
                      : strings.t(
                          'git.branchSwitcher.commitDialog.description',
                          {'target': st.targetBranchName},
                        ),
                ),
                Padding(
                  padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (blocked) ...[
                        // Reference: warning banner above the files panel
                        // (`space-y-5` = 20 between them).
                        GitNotice(
                          message: strings.t(
                            'git.branchSwitcher.blockedDialog.helper',
                          ),
                        ),
                        const SizedBox(height: 20),
                        GitPanel(
                          child: GitAffectedFilesList(
                            label: strings.t(
                              'git.branchSwitcher.blockedDialog.filesLabel',
                            ),
                            count: strings.t(
                              'git.branchSwitcher.commitDialog.changesValue',
                              {'files': strings.files(st.fileCount)},
                            ),
                            files: st.affectedFiles,
                            strings: strings,
                          ),
                        ),
                      ] else ...[
                        GitPanel(
                          child: Column(
                            children: [
                              GitLabelValueRow(
                                label: strings.t(
                                  'git.branchSwitcher.commitDialog.currentBranchLabel',
                                ),
                                value: GitCode(st.currentBranchName ?? ''),
                              ),
                              GitLabelValueRow(
                                border: true,
                                label: strings.t(
                                  'git.branchSwitcher.commitDialog.changesLabel',
                                ),
                                value: Text(
                                  strings.t(
                                    'git.branchSwitcher.commitDialog.changesValue',
                                    {'files': strings.files(st.fileCount)},
                                  ),
                                  style: t.base.copyWith(
                                    color: colors.foregroundSubtle,
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ),
                        // Reference commit step (GitBranchDialogs.tsx,
                        // space-y-5 = 20 between the panel, the identity
                        // warning banner and the message block).
                        if (!hasIdentity) ...[
                          const SizedBox(height: 20),
                          GitNotice(
                            message: strings.t(
                              'git.branchSwitcher.commitDialog.identityMissing',
                            ),
                          ),
                        ],
                        const SizedBox(height: 20),
                        Text(
                          strings.t(
                            'git.branchSwitcher.commitDialog.messageLabel',
                          ),
                          style: t.base.copyWith(
                            fontWeight: FontWeight.w600,
                            color: colors.foreground,
                          ),
                        ),
                        const SizedBox(height: 8),
                        TextField(
                          controller: _text,
                          minLines: 3,
                          maxLines: 6,
                          onChanged: c.setCommitMessage,
                          style: t.base.copyWith(color: colors.foreground),
                          decoration: InputDecoration(
                            hintText: strings.t(
                              'git.branchSwitcher.commitDialog.messagePlaceholder',
                            ),
                            border: OutlineInputBorder(
                              borderRadius: context.shape.lgRadius,
                              borderSide: BorderSide(color: colors.inputBorder),
                            ),
                          ),
                        ),
                        const SizedBox(height: 8),
                        Text(
                          strings.t(
                            'git.branchSwitcher.commitDialog.messageHelper',
                          ),
                          style: t.sm.copyWith(color: colors.foregroundSubtle),
                        ),
                        if (c.commitError != null) ...[
                          const SizedBox(height: 20),
                          Text(
                            c.commitError!,
                            style: t.base.copyWith(
                              color: reevLegibleOn(
                                colors.destructive,
                                colors.surface,
                                colors.foreground,
                              ),
                            ),
                          ),
                        ],
                      ],
                      GitFooter(
                        children: [
                          ReevButton(
                            label: strings.t('common.cancel'),
                            variant: ReevButtonVariant.secondary,
                            onPressed: c.mutationPending ? null : c.resetAssist,
                          ),
                          ReevButton(
                            label: strings.t(
                              blocked
                                  ? 'git.branchSwitcher.blockedDialog.submitAction'
                                  : 'git.branchSwitcher.commitDialog.confirm',
                            ),
                            icon: c.mutationPending ? const GitSpinner() : null,
                            onPressed:
                                c.mutationPending || (!blocked && !hasIdentity)
                                ? null
                                : blocked
                                ? c.openSwitchCommitDialog
                                : c.commitAndSwitchBranch,
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Blocked-switch dialog file list (reference GitBranchDialogs.tsx: header
/// row with label and count, then `space-y-1 p-1 max-h-56 overflow-y-auto`
/// rows `h-10 rounded-lg bg-background/50 px-3`, path left, +added -removed
/// right). Rows are fixed height, so the list is lazy and capped at 224.
class GitAffectedFilesList extends StatelessWidget {
  const GitAffectedFilesList({
    super.key,
    required this.label,
    required this.count,
    required this.files,
    required this.strings,
  });
  final String label;
  final String count;
  final List<GitCommitPreviewFile> files;
  final GitStrings strings;

  static const double rowHeight = 40;
  static const double gap = 4;
  static const double maxHeight = 224;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    const extent = rowHeight + gap;
    final natural = files.length * extent + gap;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s4,
            vertical: ReevSpacing.s3,
          ),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(
                label,
                style: t.base.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              Text(
                count,
                style: t.base.copyWith(color: colors.foregroundSubtle),
              ),
            ],
          ),
        ),
        SizedBox(
          key: const Key('git-affected-files'),
          height: natural < maxHeight ? natural : maxHeight,
          child: ListView.builder(
            padding: const EdgeInsetsDirectional.only(
              start: gap,
              end: gap,
              top: gap,
            ),
            itemExtent: extent,
            itemCount: files.length,
            itemBuilder: (context, i) {
              final f = files[i];
              return Padding(
                padding: const EdgeInsetsDirectional.only(bottom: gap),
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: colors.background.withValues(alpha: 0.5),
                    borderRadius: context.shape.lgRadius,
                  ),
                  child: Padding(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: ReevSpacing.s3,
                    ),
                    child: Row(
                      children: [
                        Expanded(
                          child: GitFileLabel(
                            path: f.workspaceRelativePath,
                            bold: true,
                          ),
                        ),
                        const SizedBox(width: ReevSpacing.s4),
                        GitStats(
                          added: f.added,
                          removed: f.removed,
                          strings: strings,
                        ),
                      ],
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ],
    );
  }
}
