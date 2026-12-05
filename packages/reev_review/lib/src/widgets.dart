import 'package:flutter/semantics.dart' show CustomSemanticsAction;
import 'package:material_ui/material_ui.dart';
import 'package:reev_code/reev_code.dart';
import 'package:reev_design/reev_design.dart';

import 'comment_dialog.dart';
import 'controller.dart';
import 'models.dart';
import 'strings.dart';

String _ltr(String s) => '\u2066$s\u2069';

Color _legible(BuildContext c, Color accent, {double min = 3}) =>
    reevLegibleOn(accent, c.colors.surface, c.colors.foreground, min: min);

/// "+a -b" counts. LTR-isolated so signs never swap sides in Arabic.
class ReviewStats extends StatelessWidget {
  const ReviewStats({super.key, required this.added, required this.removed});
  final int added;
  final int removed;
  @override
  Widget build(BuildContext context) {
    final t = context.typography.sm;
    final colors = context.colors;
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            _ltr('+$added'),
            style: t.copyWith(color: colors.diffAddedText(colors.surface)),
          ),
          const SizedBox(width: ReevSpacing.s1),
          Text(
            _ltr('-$removed'),
            style: t.copyWith(color: colors.diffRemovedText(colors.surface)),
          ),
        ],
      ),
    );
  }
}

IconData _kindIcon(ReviewFileKind k) => switch (k) {
  ReviewFileKind.added => Icons.add_circle_outline,
  ReviewFileKind.modified => Icons.edit_outlined,
  ReviewFileKind.deleted => Icons.remove_circle_outline,
  ReviewFileKind.renamed => Icons.drive_file_rename_outline,
  ReviewFileKind.binary => Icons.data_object,
};

String _kindLabel(ReviewStrings s, ReviewFileKind k) => s.t(switch (k) {
  ReviewFileKind.added => 'kindAdded',
  ReviewFileKind.modified => 'kindModified',
  ReviewFileKind.deleted => 'kindDeleted',
  ReviewFileKind.renamed => 'kindRenamed',
  ReviewFileKind.binary => 'kindBinary',
});

/// Error or stale notice with a clear action. Shown inside the sheets and the
/// summary card.
class ReviewIssueBanner extends StatelessWidget {
  const ReviewIssueBanner({super.key, required this.controller});
  final ReviewController controller;
  @override
  Widget build(BuildContext context) {
    final i = controller.issue;
    if (i == null) return const SizedBox.shrink();
    final s = ReviewStrings.of(context);
    final id = switch (i) {
      ReviewIssue.stale => 'stale',
      ReviewIssue.applyFailed => 'applyFailed',
      ReviewIssue.loadFailed => 'loadFailed',
      ReviewIssue.commitFailed => 'commitFailed',
      ReviewIssue.prFailed => 'prFailed',
    };
    return Padding(
      padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
      child: ReevBanner(
        kind: i == ReviewIssue.stale
            ? ReevBannerKind.warning
            : ReevBannerKind.destructive,
        message: s.t(id),
        action: ReevButton(
          label: i == ReviewIssue.stale ? s.t('reload') : s.t('close'),
          size: ReevButtonSize.compact,
          variant: ReevButtonVariant.secondary,
          onPressed: () {
            controller.clearIssue();
            if (i == ReviewIssue.stale) controller.load();
          },
        ),
      ),
    );
  }
}

/// Turn summary card: "N files +a -b", decision counts, and the entry points.
class ReviewSummaryCard extends StatelessWidget {
  const ReviewSummaryCard({
    super.key,
    required this.controller,
    required this.onReview,
    required this.onCommit,
    required this.onRewind,
  });
  final ReviewController controller;
  final VoidCallback onReview;
  final VoidCallback onCommit;
  final VoidCallback onRewind;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final s = ReviewStrings.of(context);
        final colors = context.colors;
        final t = context.typography;
        final sum = controller.summary;
        if (sum == null) return const SizedBox.shrink();
        final bash = sum.files.any((f) => f.source == ReviewChangeSource.bash);
        return ReevFakeGlass(
          borderRadius: context.shape.x2lRadius,
          padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              ReviewIssueBanner(controller: controller),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      s.t('turnTitle'),
                      style: t.base.copyWith(
                        color: colors.foregroundSubtle,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  ReviewStats(added: sum.added, removed: sum.removed),
                ],
              ),
              const SizedBox(height: ReevSpacing.s1),
              Text(
                s.files(sum.fileCount),
                style: t.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: ReevSpacing.s1),
              Text(
                [
                  if (controller.pending > 0)
                    s.t('pending', {'n': controller.pending}),
                  if (controller.accepted > 0)
                    s.t('accepted', {'n': controller.accepted}),
                  if (controller.rejected > 0)
                    s.t('rejected', {'n': controller.rejected}),
                ].join('  ·  '),
                style: t.sm.copyWith(color: colors.foregroundSubtle),
              ),
              if (bash)
                Padding(
                  // token-ok: 2px optical gap
                  padding: const EdgeInsetsDirectional.only(top: 2),
                  child: Text(
                    s.t('bashSource'),
                    style: t.sm.copyWith(color: colors.foregroundSubtlest),
                  ),
                ),
              if (sum.noGit)
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                    top: ReevSpacing.s2,
                  ),
                  child: ReevBanner(
                    kind: ReevBannerKind.info,
                    message: s.t('noGit'),
                  ),
                ),
              const SizedBox(height: ReevSpacing.s3),
              Wrap(
                spacing: ReevSpacing.s2,
                runSpacing: ReevSpacing.s2,
                children: [
                  ReevButton(
                    label: s.t('review'),
                    size: ReevButtonSize.compact,
                    onPressed: onReview,
                  ),
                  if (!sum.noGit)
                    ReevButton(
                      label: s.t('commit'),
                      size: ReevButtonSize.compact,
                      variant: ReevButtonVariant.secondary,
                      onPressed: controller.commitCandidates.isEmpty
                          ? null
                          : onCommit,
                    ),
                  ReevButton(
                    label: s.t('rewind'),
                    size: ReevButtonSize.compact,
                    variant: ReevButtonVariant.ghost,
                    onPressed: onRewind,
                  ),
                ],
              ),
            ],
          ),
        );
      },
    );
  }
}

Future<void> showReviewSheet(BuildContext context, ReviewController c) =>
    showReevSheet<void>(
      context: context,
      builder: (_) => ReevSheet(child: ReviewSheetBody(controller: c)),
    );

/// File list (pill strips with swipe) and, on tap, the per-hunk file page.
class ReviewSheetBody extends StatefulWidget {
  const ReviewSheetBody({super.key, required this.controller});
  final ReviewController controller;
  @override
  State<ReviewSheetBody> createState() => _ReviewSheetBodyState();
}

class _ReviewSheetBodyState extends State<ReviewSheetBody> {
  ReviewFile? _open;

  @override
  Widget build(BuildContext context) {
    final h = MediaQuery.sizeOf(context).height * 0.78;
    return SizedBox(
      height: h,
      child: ListenableBuilder(
        listenable: widget.controller,
        builder: (context, _) => _open == null
            ? _list(context)
            : _FilePage(
                controller: widget.controller,
                file: _open!,
                onBack: () => setState(() => _open = null),
              ),
      ),
    );
  }

  Widget _list(BuildContext context) {
    final c = widget.controller;
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final sum = c.summary;
    if (c.loading || sum == null) {
      return const Center(child: CircularProgressIndicator());
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                s.files(sum.fileCount),
                style: t.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            ReviewStats(added: sum.added, removed: sum.removed),
          ],
        ),
        const SizedBox(height: ReevSpacing.s2),
        ReviewIssueBanner(controller: c),
        Wrap(
          spacing: ReevSpacing.s2,
          runSpacing: ReevSpacing.s1,
          children: [
            ReevButton(
              label: s.t('acceptAll'),
              size: ReevButtonSize.compact,
              variant: ReevButtonVariant.secondary,
              onPressed: () async {
                for (final f in c.listed) {
                  await c.accept(f.path);
                }
              },
            ),
            ReevButton(
              label: s.t('rejectAll'),
              size: ReevButtonSize.compact,
              variant: ReevButtonVariant.destructive,
              onPressed: () async {
                final ok = await showReevConfirm(
                  context: context,
                  title: s.t('rejectAll'),
                  message: s.t('rewindBody'),
                  confirmLabel: s.t('rejectAll'),
                  cancelLabel: s.t('cancel'),
                  destructive: true,
                );
                if (ok != true) return;
                for (final f in c.listed) {
                  await c.reject(f.path);
                }
              },
            ),
            if (c.canUndo)
              ReevButton(
                label: s.t('undo'),
                size: ReevButtonSize.compact,
                variant: ReevButtonVariant.ghost,
                onPressed: c.undo,
              ),
          ],
        ),
        const SizedBox(height: ReevSpacing.s2),
        Padding(
          padding: const EdgeInsetsDirectional.only(start: ReevSpacing.s2),
          child: Text(
            s.t('swipeHint'),
            style: t.sm.copyWith(color: colors.foregroundSubtlest),
          ),
        ),
        const SizedBox(height: ReevSpacing.s1),
        Expanded(
          child: ListView.builder(
            itemCount: c.listed.length + (c.hiddenCount > 0 ? 1 : 0),
            itemBuilder: (context, i) {
              if (i < c.listed.length) {
                final f = c.listed[i];
                return _FileRow(c, f, () => setState(() => _open = f));
              }
              return Padding(
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                child: Text(
                  s.t('moreFiles', {'n': c.hiddenCount}),
                  style: t.sm.copyWith(color: colors.foregroundSubtle),
                ),
              );
            },
          ),
        ),
      ],
    );
  }
}

class _FileRow extends StatelessWidget {
  const _FileRow(this.c, this.f, this.onOpen);
  final ReviewController c;
  final ReviewFile f;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final d = c.decisionOf(f.path);
    final busy = c.isBusy(f.path);
    final trailing = busy
        ? const SizedBox(
            width: 18,
            height: 18,
            child: CircularProgressIndicator(strokeWidth: 2),
          )
        : switch (d) {
            FileDecision.accepted => Icon(
              Icons.check_circle,
              size: 20,
              color: colors.diffAddedText(colors.surface),
            ),
            FileDecision.rejected => Icon(
              Icons.undo,
              size: 20,
              color: colors.diffRemovedText(colors.surface),
            ),
            FileDecision.pending => Icon(
              Icons.radio_button_unchecked,
              size: 20,
              color: colors.foregroundSubtlest,
            ),
          };
    final label =
        '${f.path}, ${_kindLabel(s, f.kind)}, +${f.added} -${f.removed}, '
        '${s.t(d == FileDecision.pending
            ? 'pending'
            : d == FileDecision.accepted
            ? 'accepted'
            : 'rejected', {'n': 1})}';
    return Semantics(
      customSemanticsActions: {
        CustomSemanticsAction(label: s.t('accept')): () => c.accept(f.path),
        CustomSemanticsAction(label: s.t('reject')): () => c.reject(f.path),
      },
      child: ClipRRect(
        borderRadius: context.shape.fullRadius,
        child: Dismissible(
          key: ValueKey('file:${f.path}'),
          confirmDismiss: (dir) async {
            if (dir == DismissDirection.startToEnd) {
              c.accept(f.path);
            } else {
              c.reject(f.path);
            }
            return false;
          },
          background: _swipeBg(
            context,
            s.t('accept'),
            Icons.check,
            colors.diffAdded,
            true,
          ),
          secondaryBackground: _swipeBg(
            context,
            s.t('reject'),
            Icons.undo,
            colors.diffRemoved,
            false,
          ),
          child: ReevPillRow(
            title: _ltr(f.name),
            subtitle: f.dir.isEmpty
                ? _kindLabel(s, f.kind)
                : '${_kindLabel(s, f.kind)}  ·  ${_ltr(f.dir)}',
            badge: ReviewStats(added: f.added, removed: f.removed),
            leading: Icon(
              _kindIcon(f.kind),
              size: 20,
              color: colors.foregroundSubtle,
            ),
            trailing: trailing,
            onTap: onOpen,
            semanticLabel: label,
          ),
        ),
      ),
    );
  }

  Widget _swipeBg(
    BuildContext context,
    String label,
    IconData icon,
    Color tint,
    bool start,
  ) {
    final t = context.typography;
    final fg = _legible(context, tint, min: 4.5);
    return Container(
      color: tint.withValues(alpha: 0.16),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s4,
      ),
      alignment: start
          ? AlignmentDirectional.centerStart
          : AlignmentDirectional.centerEnd,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 18, color: fg),
          const SizedBox(width: ReevSpacing.s2),
          Text(label, style: t.base.copyWith(color: fg)),
        ],
      ),
    );
  }
}

class _FilePage extends StatefulWidget {
  const _FilePage({
    required this.controller,
    required this.file,
    required this.onBack,
  });
  final ReviewController controller;
  final ReviewFile file;
  final VoidCallback onBack;
  @override
  State<_FilePage> createState() => _FilePageState();
}

class _FilePageState extends State<_FilePage> {
  bool _loaded = false;
  bool _held = false;

  @override
  void initState() {
    super.initState();
    _load(false);
  }

  Future<void> _load(bool force) async {
    final ok = await widget.controller.loadDiff(widget.file, force: force);
    if (!mounted) return;
    setState(() {
      _loaded = ok;
      _held = !ok;
    });
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    final f = widget.file;
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final d = c.decisionOf(f.path);
    final diff = c.diffOf(f.path);
    Widget body;
    if (f.isBinary) {
      body = _note(context, s.t('binary'));
    } else if (_held && !_loaded) {
      body = _note(
        context,
        f.isLock ? '${s.t('lockfile')}. ${s.t('largeDiff')}' : s.t('largeDiff'),
        action: ReevButton(
          label: s.t('loadDiff'),
          size: ReevButtonSize.compact,
          variant: ReevButtonVariant.secondary,
          onPressed: () => _load(true),
        ),
      );
    } else if (diff == null) {
      body = const Center(child: CircularProgressIndicator());
    } else {
      body = ReevHunkReview(
        file: diff,
        decisions: c.hunksOf(f.path),
        onDecision: (h, dec) => c.decideHunk(f.path, h, dec),
        onComment: c.onSendComment == null
            ? null
            : (h, line) =>
                  showReviewCommentDialog(context, c, f.path, h, line: line),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Semantics(
              button: true,
              label: s.t('back'),
              excludeSemantics: true,
              child: ReevFocusRing(
                child: InkWell(
                  borderRadius: context.shape.fullRadius,
                  onTap: widget.onBack,
                  child: SizedBox(
                    width: 44,
                    height: 44,
                    child: Icon(
                      Directionality.of(context) == TextDirection.rtl
                          ? Icons.arrow_forward
                          : Icons.arrow_back,
                      size: 20,
                      color: colors.foreground,
                    ),
                  ),
                ),
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    _ltr(f.name),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.base.copyWith(
                      color: colors.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  ReviewStats(added: f.added, removed: f.removed),
                ],
              ),
            ),
            if (c.canUndo)
              ReevButton(
                label: s.t('undo'),
                size: ReevButtonSize.compact,
                variant: ReevButtonVariant.ghost,
                onPressed: c.undo,
              ),
          ],
        ),
        ReviewIssueBanner(controller: c),
        Expanded(
          child: ClipRRect(borderRadius: context.shape.lgRadius, child: body),
        ),
        const SizedBox(height: ReevSpacing.s2),
        Row(
          children: [
            Expanded(
              child: ReevButton(
                label: s.t('reject'),
                variant: d == FileDecision.rejected
                    ? ReevButtonVariant.primary
                    : ReevButtonVariant.secondary,
                expand: true,
                onPressed: c.isBusy(f.path) ? null : () => c.reject(f.path),
              ),
            ),
            const SizedBox(width: ReevSpacing.s2),
            Expanded(
              child: ReevButton(
                label: s.t('accept'),
                variant: d == FileDecision.accepted
                    ? ReevButtonVariant.primary
                    : ReevButtonVariant.secondary,
                expand: true,
                onPressed: c.isBusy(f.path) ? null : () => c.accept(f.path),
              ),
            ),
          ],
        ),
      ],
    );
  }

  Widget _note(BuildContext context, String text, {Widget? action}) {
    final colors = context.colors;
    return Container(
      color: colors.surface,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
      alignment: Alignment.center,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            text,
            textAlign: TextAlign.center,
            style: context.typography.base.copyWith(
              color: colors.foregroundSubtle,
            ),
          ),
          if (action != null) ...[
            const SizedBox(height: ReevSpacing.s3),
            action,
          ],
        ],
      ),
    );
  }
}

// ---------------------------------------------------------------- rewind

Future<void> showRewindSheet(BuildContext context, ReviewController c) {
  c.loadRewind();
  return showReevSheet<void>(
    context: context,
    builder: (_) => ReevSheet(child: RewindSheetBody(controller: c)),
  );
}

class RewindSheetBody extends StatelessWidget {
  const RewindSheetBody({super.key, required this.controller});
  final ReviewController controller;

  @override
  Widget build(BuildContext context) {
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final c = controller;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(context).height * 0.8,
      ),
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              s.t('rewindTitle'),
              style: t.lg.copyWith(
                color: colors.foreground,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: ReevSpacing.s2),
            ReviewIssueBanner(controller: c),
            Text(
              c.conflicts.isEmpty ? s.t('rewindClean') : s.t('rewindBody'),
              style: t.base.copyWith(color: colors.foregroundSubtle),
            ),
            const SizedBox(height: ReevSpacing.s3),
            if (c.conflicts.isNotEmpty)
              Flexible(
                child: ReevPillList.builder(
                  label: s.t('conflictsTitle'),
                  itemCount: c.conflicts.length,
                  itemBuilder: (context, i) {
                    final x = c.conflicts[i];
                    return ReevPillRow(
                      title: _ltr(x.path),
                      subtitle: s.t(switch (x.kind) {
                        RestoreConflictKind.modifiedSince => 'modifiedSince',
                        RestoreConflictKind.deletedSince => 'deletedSince',
                        RestoreConflictKind.createdSince => 'createdSince',
                      }),
                      leading: Icon(
                        Icons.warning_amber_rounded,
                        size: 20,
                        color: _legible(context, colors.warning),
                      ),
                    );
                  },
                ),
              ),
            const SizedBox(height: ReevSpacing.s3),
            Wrap(
              spacing: ReevSpacing.s2,
              runSpacing: ReevSpacing.s2,
              alignment: WrapAlignment.end,
              children: [
                ReevButton(
                  label: s.t('cancel'),
                  variant: ReevButtonVariant.ghost,
                  onPressed: () => Navigator.of(context).maybePop(),
                ),
                ReevButton(
                  label: c.conflicts.isEmpty
                      ? s.t('rewind')
                      : s.t('rewindSafe'),
                  variant: ReevButtonVariant.secondary,
                  onPressed: c.rewinding
                      ? null
                      : () async {
                          final nav = Navigator.of(context);
                          if (await c.rewind(overwrite: false)) nav.maybePop();
                        },
                ),
                if (c.conflicts.isNotEmpty)
                  ReevButton(
                    label: s.t('rewindAll'),
                    variant: ReevButtonVariant.destructive,
                    onPressed: c.rewinding
                        ? null
                        : () async {
                            final nav = Navigator.of(context);
                            final ok = await showReevConfirm(
                              context: context,
                              title: s.t('overwriteTitle'),
                              message: s.t('overwriteBody', {
                                'n': c.conflicts.length,
                              }),
                              confirmLabel: s.t('overwrite'),
                              cancelLabel: s.t('cancel'),
                              destructive: true,
                            );
                            if (ok == true && await c.rewind(overwrite: true)) {
                              nav.maybePop();
                            }
                          },
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

// ---------------------------------------------------------------- commit

Future<void> showCommitSheet(
  BuildContext context,
  ReviewController c, {
  VoidCallback? onOpenPr,
}) {
  c.prepareCommit();
  return showReevSheet<void>(
    context: context,
    builder: (_) => ReevSheet(
      child: CommitSheetBody(controller: c, onOpenPr: onOpenPr),
    ),
  );
}

class CommitSheetBody extends StatefulWidget {
  const CommitSheetBody({super.key, required this.controller, this.onOpenPr});
  final ReviewController controller;
  final VoidCallback? onOpenPr;
  @override
  State<CommitSheetBody> createState() => _CommitSheetBodyState();
}

class _CommitSheetBodyState extends State<CommitSheetBody> {
  late final TextEditingController _msg = TextEditingController(
    text: widget.controller.commitMessage,
  );
  bool _edited = false;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_sync);
  }

  void _sync() {
    // Take the generated message once, then never overwrite the user's edits.
    if (!_edited && _msg.text != widget.controller.commitMessage) {
      _msg.text = widget.controller.commitMessage;
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_sync);
    _msg.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(context).height * 0.82,
      ),
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final done = c.committedHash != null;
          final blocked = c.secrets.isNotEmpty || c.scanFailed;
          final canCommit =
              !done &&
              !c.committing &&
              !c.generatingMessage &&
              c.commitMessage.trim().isNotEmpty &&
              c.commitPaths.isNotEmpty;
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                s.t('commitTitle'),
                style: t.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              ReviewIssueBanner(controller: c),
              Flexible(
                child: ReevLazyShrinkList.builder(
                  minItemExtent: ReevPillList.minRowExtent,
                  lazyCount: c.commitCandidates.length,
                  itemCount: (done ? 1 : 0) +
                      2 +
                      (c.scanFailed ? 1 : 0) +
                      (c.secrets.isNotEmpty ? 1 : 0) +
                      1 +
                      c.commitCandidates.length +
                      1,
                  itemBuilder: (context, i) {
                    var j = i;
                    if (done) {
                      if (j == 0) {
                        return Padding(
                          padding: const EdgeInsetsDirectional.only(
                            bottom: ReevSpacing.s2,
                          ),
                          child: ReevBanner(
                            kind: ReevBannerKind.info,
                            message: s.t('committed', {
                              'hash': _ltr(c.committedHash!),
                            }),
                          ),
                        );
                      }
                      j--;
                    }
                    if (j == 0) {
                      return TextField(
                        controller: _msg,
                        enabled: !done,
                        minLines: 3,
                        maxLines: 8,
                        keyboardType: TextInputType.multiline,
                        onChanged: (v) {
                          _edited = true;
                          c.setCommitMessage(v);
                        },
                        style: t.base.copyWith(color: colors.foreground),
                        decoration: InputDecoration(
                          labelText: c.generatingMessage
                              ? s.t('generating')
                              : s.t('message'),
                          border: OutlineInputBorder(
                            borderRadius: context.shape.xlRadius,
                            borderSide: BorderSide(color: colors.inputBorder),
                          ),
                        ),
                      );
                    }
                    if (j == 1) return const SizedBox(height: ReevSpacing.s2);
                    j -= 2;
                    if (c.scanFailed) {
                      if (j == 0) {
                        return Padding(
                          padding: const EdgeInsetsDirectional.only(
                            bottom: ReevSpacing.s2,
                          ),
                          child: ReevBanner(
                            kind: ReevBannerKind.destructive,
                            message: s.t('scanFailed'),
                          ),
                        );
                      }
                      j--;
                    }
                    if (c.secrets.isNotEmpty) {
                      if (j == 0) {
                        return Padding(
                          padding: const EdgeInsetsDirectional.only(
                            bottom: ReevSpacing.s2,
                          ),
                          child: ReevBanner(
                            kind: ReevBannerKind.destructive,
                            title: s.t('secretsTitle'),
                            message:
                                '${s.t('secretsBody')}\n${c.secrets.map((e) => s.t('secretAt', {'kind': e.kind, 'path': _ltr(e.path), 'line': e.line})).join('\n')}',
                          ),
                        );
                      }
                      j--;
                    }
                    if (j == 0) {
                      return ReevPillListLabel(
                        label: s.files(c.commitPaths.length),
                      );
                    }
                    j--;
                    if (j < c.commitCandidates.length) {
                      final f = c.commitCandidates[j];
                      return ReevPillRow(
                        title: _ltr(f.name),
                        subtitle: f.dir.isEmpty ? null : _ltr(f.dir),
                        badge: ReviewStats(
                          added: f.added,
                          removed: f.removed,
                        ),
                        trailing: Icon(
                          c.deselected.contains(f.path)
                              ? Icons.radio_button_unchecked
                              : Icons.check_circle,
                          size: 20,
                          color: c.deselected.contains(f.path)
                              ? colors.foregroundSubtlest
                              : colors.brand,
                        ),
                        onTap: done ? null : () => c.toggleCommitFile(f.path),
                        semanticLabel:
                            '${_ltr(f.path)}, ${s.t(c.deselected.contains(f.path) ? 'fileNotSelected' : 'fileSelected')}',
                      );
                    }
                    return Padding(
                      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                      child: Text(
                        s.t('commitNote'),
                        style: t.sm.copyWith(color: colors.foregroundSubtle),
                      ),
                    );
                  },
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              Wrap(
                spacing: ReevSpacing.s2,
                runSpacing: ReevSpacing.s2,
                alignment: WrapAlignment.end,
                children: [
                  ReevButton(
                    label: s.t('close'),
                    variant: ReevButtonVariant.ghost,
                    onPressed: () => Navigator.of(context).maybePop(),
                  ),
                  if (done && widget.onOpenPr != null)
                    ReevButton(label: s.t('prOpen'), onPressed: widget.onOpenPr)
                  else ...[
                    if (blocked && canCommit)
                      ReevButton(
                        label: s.t('commitAnyway'),
                        variant: ReevButtonVariant.destructive,
                        onPressed: () => c.commit(anyway: true),
                      ),
                    ReevButton(
                      label: s.t('commitButton', {'n': c.commitPaths.length}),
                      onPressed: canCommit && !blocked
                          ? () => c.commit()
                          : null,
                    ),
                  ],
                ],
              ),
            ],
          );
        },
      ),
    );
  }
}

// -------------------------------------------------------------- PR and CI

Future<void> showPrSheet(
  BuildContext context,
  ReviewController c, {
  required String base,
  required String head,
  VoidCallback? onOpenVault,
  void Function(String url)? onOpenUrl,
}) {
  c.checkToken();
  return showReevSheet<void>(
    context: context,
    builder: (_) => ReevSheet(
      child: PrSheetBody(
        controller: c,
        base: base,
        head: head,
        onOpenVault: onOpenVault,
        onOpenUrl: onOpenUrl,
      ),
    ),
  );
}

class PrSheetBody extends StatefulWidget {
  const PrSheetBody({
    super.key,
    required this.controller,
    required this.base,
    required this.head,
    this.onOpenVault,
    this.onOpenUrl,
  });
  final ReviewController controller;
  final String base;
  final String head;
  final VoidCallback? onOpenVault;
  final void Function(String url)? onOpenUrl;
  @override
  State<PrSheetBody> createState() => _PrSheetBodyState();
}

class _PrSheetBodyState extends State<PrSheetBody> {
  late final TextEditingController _title;
  late final TextEditingController _body;

  @override
  void initState() {
    super.initState();
    final lines = widget.controller.commitMessage.trim().split('\n');
    _title = TextEditingController(text: lines.first);
    _body = TextEditingController(text: lines.skip(1).join('\n').trim());
  }

  @override
  void dispose() {
    _title.dispose();
    _body.dispose();
    super.dispose();
  }

  InputDecoration _deco(BuildContext context, String label) => InputDecoration(
    labelText: label,
    border: OutlineInputBorder(
      borderRadius: context.shape.xlRadius,
      borderSide: BorderSide(color: context.colors.inputBorder),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(context).height * 0.82,
      ),
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final pr = c.pr;
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                s.t('prTitle'),
                style: t.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              ReviewIssueBanner(controller: c),
              Flexible(
                child: ListView(
                  shrinkWrap: true,
                  children: [
                    if (c.hasToken == false)
                      Padding(
                        padding: const EdgeInsetsDirectional.only(
                          bottom: ReevSpacing.s2,
                        ),
                        child: ReevBanner(
                          kind: ReevBannerKind.warning,
                          message: s.t('prNoToken'),
                          action: widget.onOpenVault == null
                              ? null
                              : ReevButton(
                                  label: s.t('prAddToken'),
                                  size: ReevButtonSize.compact,
                                  variant: ReevButtonVariant.secondary,
                                  onPressed: widget.onOpenVault,
                                ),
                        ),
                      ),
                    if (pr != null)
                      Padding(
                        padding: const EdgeInsetsDirectional.only(
                          bottom: ReevSpacing.s2,
                        ),
                        child: ReevBanner(
                          kind: ReevBannerKind.info,
                          message: s.t('prCreated', {'n': pr.number}),
                        ),
                      ),
                    TextField(
                      controller: _title,
                      enabled: pr == null,
                      style: t.base.copyWith(color: colors.foreground),
                      decoration: _deco(context, s.t('prTitleField')),
                    ),
                    const SizedBox(height: ReevSpacing.s2),
                    TextField(
                      controller: _body,
                      enabled: pr == null,
                      minLines: 3,
                      maxLines: 6,
                      keyboardType: TextInputType.multiline,
                      style: t.base.copyWith(color: colors.foreground),
                      decoration: _deco(context, s.t('prBodyField')),
                    ),
                    const SizedBox(height: ReevSpacing.s2),
                    ReevPillList(
                      children: [
                        ReevPillRow(
                          title: s.t('prHead'),
                          subtitle: _ltr(widget.head),
                        ),
                        ReevPillRow(
                          title: s.t('prBase'),
                          subtitle: _ltr(widget.base),
                        ),
                      ],
                    ),
                    if (pr != null) ...[
                      const SizedBox(height: ReevSpacing.s3),
                      Align(
                        alignment: AlignmentDirectional.centerStart,
                        child: ReviewCiChip(
                          controller: c,
                          onTap: () => showCiSheet(
                            context,
                            c,
                            onOpenUrl: widget.onOpenUrl,
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              Wrap(
                spacing: ReevSpacing.s2,
                runSpacing: ReevSpacing.s2,
                alignment: WrapAlignment.end,
                children: [
                  ReevButton(
                    label: s.t('close'),
                    variant: ReevButtonVariant.ghost,
                    onPressed: () => Navigator.of(context).maybePop(),
                  ),
                  if (pr != null && widget.onOpenUrl != null)
                    ReevButton(
                      label: s.t('openPr'),
                      variant: ReevButtonVariant.secondary,
                      onPressed: () => widget.onOpenUrl!(pr.url),
                    )
                  else if (pr == null)
                    ReevButton(
                      label: s.t('prOpen'),
                      onPressed:
                          c.hasToken != true ||
                              c.creatingPr ||
                              _title.text.trim().isEmpty
                          ? null
                          : () => c.createPr(
                              title: _title.text.trim(),
                              body: _body.text.trim(),
                              base: widget.base,
                              head: widget.head,
                            ),
                    ),
                ],
              ),
            ],
          );
        },
      ),
    );
  }
}

/// CI status pill. Tap opens the details sheet.
class ReviewCiChip extends StatelessWidget {
  const ReviewCiChip({
    super.key,
    required this.controller,
    required this.onTap,
  });
  final ReviewController controller;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final s = ReviewStrings.of(context);
        final colors = context.colors;
        final st = controller.ci.state;
        final (label, icon, tint) = switch (st) {
          CiState.none => (
            s.t('ciNone'),
            Icons.remove_circle_outline,
            colors.foregroundSubtle,
          ),
          CiState.pending => (s.t('ciPending'), Icons.sync, colors.warning),
          CiState.passing => (
            s.t('ciPassing'),
            Icons.check_circle,
            colors.diffAdded,
          ),
          CiState.failing => (
            s.t('ciFailing'),
            Icons.cancel,
            colors.diffRemoved,
          ),
        };
        final fg = reevLegibleOn(
          tint,
          colors.surface,
          colors.foreground,
          min: 4.5,
        );
        return Semantics(
          button: true,
          label: label,
          excludeSemantics: true,
          liveRegion: true,
          child: ReevFocusRing(
            child: InkWell(
              borderRadius: context.shape.fullRadius,
              onTap: onTap,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: Container(
                  padding: const EdgeInsetsDirectional.symmetric(
                    horizontal: ReevSpacing.s3,
                    vertical: ReevSpacing.s1,
                  ),
                  decoration: BoxDecoration(
                    color: tint.withValues(alpha: 0.14),
                    borderRadius: context.shape.fullRadius,
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(icon, size: 16, color: fg),
                      const SizedBox(width: ReevSpacing.s2),
                      Flexible(
                        child: Text(
                          label,
                          style: context.typography.sm.copyWith(
                            color: fg,
                            fontWeight: FontWeight.w600,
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
      },
    );
  }
}

Future<void> showCiSheet(
  BuildContext context,
  ReviewController c, {
  void Function(String url)? onOpenUrl,
}) => showReevSheet<void>(
  context: context,
  builder: (_) => ReevSheet(
    child: CiSheetBody(controller: c, onOpenUrl: onOpenUrl),
  ),
);

class CiSheetBody extends StatelessWidget {
  const CiSheetBody({super.key, required this.controller, this.onOpenUrl});
  final ReviewController controller;
  final void Function(String url)? onOpenUrl;

  @override
  Widget build(BuildContext context) {
    final s = ReviewStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final c = controller;
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: MediaQuery.sizeOf(context).height * 0.8,
      ),
      child: ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final ci = c.ci;
          final tail = ci.failedLogTail;
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                s.t('ciTitle'),
                style: t.lg.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              const SizedBox(height: ReevSpacing.s2),
              Align(
                alignment: AlignmentDirectional.centerStart,
                child: ReviewCiChip(controller: c, onTap: () {}),
              ),
              if (ci.state == CiState.failing &&
                  tail != null &&
                  tail.isNotEmpty) ...[
                const SizedBox(height: ReevSpacing.s3),
                Text(
                  s.t('ciLog'),
                  style: t.sm.copyWith(color: colors.foregroundSubtle),
                ),
                const SizedBox(height: ReevSpacing.s1),
                Flexible(
                  child: Container(
                    padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
                    decoration: BoxDecoration(
                      color: colors.surface,
                      borderRadius: context.shape.lgRadius,
                      border: Border.all(color: colors.border),
                    ),
                    child: SingleChildScrollView(
                      child: Directionality(
                        textDirection: TextDirection.ltr,
                        child: SelectableText(
                          tail,
                          style: t.monoBase.copyWith(color: colors.foreground),
                        ),
                      ),
                    ),
                  ),
                ),
                const SizedBox(height: ReevSpacing.s2),
                Text(
                  s.t('askFixNote'),
                  style: t.sm.copyWith(color: colors.foregroundSubtlest),
                ),
              ],
              const SizedBox(height: ReevSpacing.s3),
              Wrap(
                spacing: ReevSpacing.s2,
                runSpacing: ReevSpacing.s2,
                alignment: WrapAlignment.end,
                children: [
                  ReevButton(
                    label: s.t('close'),
                    variant: ReevButtonVariant.ghost,
                    onPressed: () => Navigator.of(context).maybePop(),
                  ),
                  if (c.pr != null && onOpenUrl != null)
                    ReevButton(
                      label: s.t('openPr'),
                      variant: ReevButtonVariant.secondary,
                      onPressed: () => onOpenUrl!(c.pr!.url),
                    ),
                  if (ci.state == CiState.failing &&
                      tail != null &&
                      tail.isNotEmpty)
                    ReevButton(
                      label: s.t('askFix'),
                      onPressed: () {
                        c.askAgentToFix();
                        Navigator.of(context).maybePop();
                      },
                    ),
                ],
              ),
            ],
          );
        },
      ),
    );
  }
}
