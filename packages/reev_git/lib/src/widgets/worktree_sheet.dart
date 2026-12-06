import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../strings.dart';
import '../worktree.dart';
import 'common.dart';

Future<void> showGitWorktreeSheet(
  BuildContext context, {
  required GitWorktreeController controller,
  required GitStrings strings,
  required void Function(String path) onOpen,
}) {
  controller.refresh();
  return showReevSheet<void>(
    context: context,
    builder: (_) => ReevSheet(
      child: GitWorktreeSheetBody(
        controller: controller,
        strings: strings,
        onOpen: onOpen,
      ),
    ),
  );
}

/// Worktree list as pill strips: tap switches the workspace, a 44 px trailing
/// button removes (with a destructive confirm). New worktree form at the end.
class GitWorktreeSheetBody extends StatefulWidget {
  const GitWorktreeSheetBody({
    super.key,
    required this.controller,
    required this.strings,
    required this.onOpen,
  });
  final GitWorktreeController controller;
  final GitStrings strings;
  final void Function(String path) onOpen;
  @override
  State<GitWorktreeSheetBody> createState() => _GitWorktreeSheetBodyState();
}

class _GitWorktreeSheetBodyState extends State<GitWorktreeSheetBody> {
  final _branch = TextEditingController();
  bool _create = true;

  @override
  void dispose() {
    _branch.dispose();
    super.dispose();
  }

  GitStrings get s => widget.strings;

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    final colors = context.colors;
    final t = context.typography;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(context).height * 0.82,
      ),
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final branch = _branch.text;
          final valid = GitWorktreeController.validBranch(branch);
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                s.t('git.worktree.title'),
                style: t.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              if (c.errorMessage != null)
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                    bottom: ReevSpacing.s2,
                  ),
                  child: ReevBanner(
                    kind: ReevBannerKind.destructive,
                    message: c.errorMessage!,
                  ),
                ),
              Flexible(
                child: ReevLazyShrinkList.builder(
                  minItemExtent: ReevPillList.minRowExtent,
                  lazyCount:
                      c.loading || c.worktrees.isEmpty ? 0 : c.worktrees.length,
                  itemCount: (c.loading || c.worktrees.isEmpty
                          ? 1
                          : c.worktrees.length) +
                      4 +
                      (valid ? 1 : 0),
                  itemBuilder: (context, i) {
                    final dataCount =
                        c.loading || c.worktrees.isEmpty ? 1 : c.worktrees.length;
                    if (i < dataCount) {
                      if (c.loading) {
                        return const Padding(
                          padding: EdgeInsetsDirectional.all(ReevSpacing.s4),
                          child: Center(child: CircularProgressIndicator()),
                        );
                      }
                      if (c.worktrees.isEmpty) {
                        // A failed read already says why in the banner above;
                        // an empty list under it would read as "this repository
                        // has no other worktrees".
                        if (c.errorMessage != null) {
                          return const SizedBox.shrink();
                        }
                        return Padding(
                          padding: const EdgeInsetsDirectional.all(
                            ReevSpacing.s4,
                          ),
                          child: Text(
                            s.t('git.worktree.empty'),
                            style: t.base.copyWith(
                              color: colors.foregroundSubtle,
                            ),
                          ),
                        );
                      }
                      return _row(context, c.worktrees[i]);
                    }
                    final j = i - dataCount;
                    if (j == 0) return const SizedBox(height: ReevSpacing.s4);
                    if (j == 1) {
                      return Padding(
                        padding: const EdgeInsetsDirectional.only(
                          start: ReevSpacing.s2,
                          bottom: ReevSpacing.s2,
                        ),
                        child: Text(
                          s.t('git.worktree.new'),
                          style: t.sm.copyWith(
                            color: colors.foregroundSubtle,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      );
                    }
                    if (j == 2) {
                      return TextField(
                        controller: _branch,
                        textDirection: TextDirection.ltr,
                        autocorrect: false,
                        enableSuggestions: false,
                        onChanged: (_) => setState(() {}),
                        style: t.monoBase.copyWith(color: colors.foreground),
                        decoration: InputDecoration(
                          labelText: s.t('git.worktree.branch'),
                          errorText: branch.isNotEmpty && !valid
                              ? s.t('git.worktree.invalidBranch')
                              : null,
                          border: OutlineInputBorder(
                            borderRadius: context.shape.xlRadius,
                            borderSide: BorderSide(color: colors.inputBorder),
                          ),
                        ),
                      );
                    }
                    if (j == 3) {
                      return Semantics(
                        container: true,
                        toggled: _create,
                        child: InkWell(
                          onTap: () => setState(() => _create = !_create),
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(minHeight: 44),
                            child: Row(
                              children: [
                                Icon(
                                  _create
                                      ? Icons.check_box
                                      : Icons.check_box_outline_blank,
                                  size: 22,
                                  color: _create
                                      ? colors.brand
                                      : colors.foregroundSubtle,
                                ),
                                const SizedBox(width: ReevSpacing.s2),
                                Expanded(
                                  child: Text(
                                    s.t('git.worktree.createBranch'),
                                    style: t.base.copyWith(
                                      color: colors.foreground,
                                    ),
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                      );
                    }
                    return Padding(
                      padding: const EdgeInsetsDirectional.only(
                        bottom: ReevSpacing.s2,
                      ),
                      child: GitCode(
                        s.t('git.worktree.pathHint', {
                          'path': c.suggestPath(branch),
                        }),
                        maxLines: 2,
                        style: t.sm.copyWith(color: colors.foregroundSubtle),
                      ),
                    );
                  },
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              Wrap(
                spacing: ReevSpacing.s2,
                alignment: WrapAlignment.end,
                children: [
                  ReevButton(
                    label: s.t('git.worktree.cancel'),
                    variant: ReevButtonVariant.ghost,
                    onPressed: () => Navigator.of(context).maybePop(),
                  ),
                  ReevButton(
                    label: s.t('git.worktree.add'),
                    onPressed: valid && !c.busy
                        ? () async {
                            if (await c.add(branch, createBranch: _create)) {
                              _branch.clear();
                            }
                            if (mounted) setState(() {});
                          }
                        : null,
                  ),
                ],
              ),
            ],
          );
        },
      ),
    );
  }

  Widget _row(BuildContext context, GitWorktree w) {
    final colors = context.colors;
    final short = w.head.length > 7 ? w.head.substring(0, 7) : w.head;
    final chips = <String>[
      if (w.isMain) s.t('git.worktree.main'),
      if (w.isCurrent) s.t('git.worktree.current'),
      if (w.locked) s.t('git.worktree.locked'),
      if (w.prunable) s.t('git.worktree.prunable'),
    ];
    final title = w.detached
        ? s.t('git.worktree.detached', {'hash': short})
        : w.branch!;
    return ReevPillRow(
      title: '\u2066$title\u2069',
      subtitle: '\u2066${w.path}\u2069',
      badge: chips.isEmpty
          ? null
          : Text(
              chips.join(' · '),
              style: context.typography.sm.copyWith(
                color: colors.foregroundSubtle,
              ),
            ),
      selected: w.isCurrent,
      onTap: w.isCurrent || w.prunable
          ? null
          : () {
              widget.onOpen(w.path);
              Navigator.of(context).maybePop();
            },
      semanticLabel:
          '$title, ${w.path}${chips.isEmpty ? '' : ', ${chips.join(', ')}'}',
      trailing: w.canRemove
          ? Semantics(
              button: true,
              label: s.t('git.worktree.remove'),
              excludeSemantics: true,
              child: ReevFocusRing(
                child: InkWell(
                  borderRadius: context.shape.fullRadius,
                  onTap: () async {
                    final ok = await showReevConfirm(
                      context: context,
                      title: s.t('git.worktree.removeTitle'),
                      message: s.t('git.worktree.removeBody', {
                        'path': '\u2066${w.path}\u2069',
                      }),
                      confirmLabel: s.t('git.worktree.remove'),
                      cancelLabel: s.t('git.worktree.cancel'),
                      destructive: true,
                    );
                    if (ok == true) await widget.controller.remove(w);
                  },
                  child: SizedBox(
                    width: 44,
                    height: 44,
                    child: Icon(
                      Icons.delete_outline,
                      size: 20,
                      color: colors.destructive,
                    ),
                  ),
                ),
              ),
            )
          : null,
    );
  }
}
