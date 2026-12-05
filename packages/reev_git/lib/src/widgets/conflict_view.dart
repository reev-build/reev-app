import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../conflict.dart';
import '../strings.dart';
import 'common.dart';

/// Conflicted files: one pill strip per file, "N of M resolved" as subtitle.
class GitConflictList extends StatelessWidget {
  const GitConflictList({super.key, required this.controller, this.onOpen});
  final GitConflictController controller;

  /// Defaults to `controller.open`.
  final ValueChanged<GitConflictFile>? onOpen;

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        if (controller.errorMessage != null && controller.files.isEmpty) {
          return Align(
            alignment: AlignmentDirectional.topCenter,
            child: Padding(
              padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
              child: GitNotice(
                message: controller.errorMessage!,
                destructive: true,
              ),
            ),
          );
        }
        if (controller.loading && controller.files.isEmpty) {
          return const Padding(
            padding: EdgeInsetsDirectional.all(ReevSpacing.s6),
            child: Center(child: GitSpinner()),
          );
        }
        if (controller.files.isEmpty) {
          return Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
            child: Center(
              child: Text(
                strings.t('git.conflict.empty'),
                style: t.base.copyWith(color: colors.foregroundSubtle),
              ),
            ),
          );
        }
        return ReevPillList.builder(
          label: strings.t('git.conflict.title'),
          itemCount: controller.files.length,
          itemBuilder: (context, i) {
            final f = controller.files[i];
            return ReevPillRow(
              title: '\u2066${f.path}\u2069',
              subtitle: f.hunkCount == 0
                  ? strings.t('git.conflict.noHunks')
                  : strings.t('git.conflict.resolvedCount', {
                      'resolved': strings.number(f.resolvedCount),
                      'total': strings.number(f.hunkCount),
                    }),
              leading: Icon(
                f.isResolved ? Icons.check_circle_outline : Icons.warning_amber,
              ),
              trailing: const Icon(Icons.chevron_right),
              onTap: f.hunkCount == 0
                  ? null
                  : () => (onOpen ?? (x) => controller.open(x.path))(f),
            );
          },
        );
      },
    );
  }
}

/// One file's hunks: ours/theirs blocks with choice buttons per hunk, then
/// "Mark resolved" (enabled once every hunk has a choice).
class GitConflictFileView extends StatelessWidget {
  const GitConflictFileView({
    super.key,
    required this.controller,
    this.onResolved,
  });
  final GitConflictController controller;
  final VoidCallback? onResolved;

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final path = controller.openPath ?? '';
        final hunks = controller.hunks;
        final hasError = controller.errorMessage != null;
        final showLoading = controller.loading && hunks.isEmpty;
        final statics = 1 + (hasError ? 1 : 0) + (showLoading ? 1 : 0);
        return ReevLazyShrinkList.builder(
          padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
          minItemExtent: ReevPillList.minRowExtent,
          lazyCount: hunks.length,
          itemCount: statics + hunks.length + (hunks.isNotEmpty ? 1 : 0),
          itemBuilder: (context, i) {
            if (i == 0) {
              return Row(
                children: [
                  Semantics(
                    button: true,
                    label: strings.t('common.back'),
                    child: IconButton(
                      tooltip: strings.t('common.back'),
                      constraints: const BoxConstraints(
                        minWidth: 44,
                        minHeight: 44,
                      ),
                      onPressed: controller.close,
                      icon: const Icon(Icons.arrow_back, size: 18),
                    ),
                  ),
                  Expanded(
                    child: GitCode(
                      path,
                      style: t.base.copyWith(
                        color: colors.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              );
            }
            var j = i - 1;
            if (hasError) {
              if (j == 0) {
                return Padding(
                  padding: const EdgeInsetsDirectional.only(
                    bottom: ReevSpacing.s2,
                  ),
                  child: GitNotice(
                    message: controller.errorMessage!,
                    destructive: true,
                  ),
                );
              }
              j--;
            }
            if (showLoading) {
              if (j == 0) {
                return const Padding(
                  padding: EdgeInsetsDirectional.all(ReevSpacing.s6),
                  child: Center(child: GitSpinner()),
                );
              }
              j--;
            }
            if (j < hunks.length) {
              final h = hunks[j];
              return _HunkCard(
                key: ValueKey('hunk:$path:${h.index}'),
                hunk: h,
                total: hunks.length,
                strings: strings,
                busy: controller.busy,
                onChoose: (c, {manual}) =>
                    controller.choose(h.index, c, manualText: manual),
              );
            }
            return Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: ReevButton(
                  label: strings.t('git.conflict.markResolved'),
                  onPressed: controller.allHunksResolved && !controller.busy
                      ? () async {
                          final ok = await controller.markResolved();
                          if (ok) onResolved?.call();
                        }
                      : null,
                ),
              ),
            );
          },
        );
      },
    );
  }
}

class _HunkCard extends StatefulWidget {
  const _HunkCard({
    super.key,
    required this.hunk,
    required this.total,
    required this.strings,
    required this.busy,
    required this.onChoose,
  });
  final GitConflictHunk hunk;
  final int total;
  final GitStrings strings;
  final bool busy;
  final void Function(GitConflictChoice, {String? manual}) onChoose;

  @override
  State<_HunkCard> createState() => _HunkCardState();
}

class _HunkCardState extends State<_HunkCard> {
  bool _editing = false;
  late final TextEditingController _text = TextEditingController(
    text: widget.hunk.manualText ?? widget.hunk.oursText,
  );

  @override
  void dispose() {
    _text.dispose();
    super.dispose();
  }

  Widget _side(
    BuildContext context, {
    required String title,
    required String ref,
    required String body,
    required Color tint,
  }) {
    final colors = context.colors;
    final t = context.typography;
    return Container(
      decoration: BoxDecoration(
        color: tint.withValues(alpha: 0.14),
        borderRadius: context.shape.lgRadius,
        border: Border.all(color: tint.withValues(alpha: 0.4)),
      ),
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s2),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: 6,
            children: [
              Text(
                title,
                style: t.sm.copyWith(
                  color: colors.foregroundSubtle,
                  fontWeight: FontWeight.w600,
                ),
              ),
              if (ref.isNotEmpty)
                GitCode(
                  ref,
                  style: t.sm.copyWith(color: colors.foregroundSubtle),
                ),
            ],
          ),
          const SizedBox(height: 4),
          // Code is always LTR and wraps (no clipping on phones).
          Directionality(
            textDirection: TextDirection.ltr,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: Text(
                body.isEmpty ? ' ' : body,
                style: t.monoBase.copyWith(color: colors.foreground),
              ),
            ),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.strings;
    final h = widget.hunk;
    final colors = context.colors;
    final t = context.typography;
    ReevButton btn(String key, GitConflictChoice c) => ReevButton(
      label: s.t(key),
      variant: h.choice == c
          ? ReevButtonVariant.primary
          : ReevButtonVariant.secondary,
      onPressed: widget.busy ? null : () => widget.onChoose(c),
    );
    return Padding(
      padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s3),
      child: Semantics(
        container: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s1),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      s.t('git.conflict.hunkTitle', {
                        'n': s.number(h.index + 1),
                        'total': s.number(widget.total),
                      }),
                      style: t.base.copyWith(
                        fontWeight: FontWeight.w600,
                        color: colors.foreground,
                      ),
                    ),
                  ),
                  if (h.choice != null)
                    Semantics(
                      liveRegion: true,
                      child: Text(
                        s.t('git.conflict.choice.${h.choice!.name}'),
                        style: t.sm.copyWith(color: colors.foregroundSubtle),
                      ),
                    ),
                ],
              ),
            ),
            _side(
              context,
              title: s.t('git.conflict.ours'),
              ref: h.oursLabel,
              body: h.oursText,
              tint: colors.diffRemoved,
            ),
            const SizedBox(height: 6),
            _side(
              context,
              title: s.t('git.conflict.theirs'),
              ref: h.theirsLabel,
              body: h.theirsText,
              tint: colors.diffAdded,
            ),
            const SizedBox(height: 8),
            Wrap(
              spacing: 8,
              runSpacing: 0,
              children: [
                btn('git.conflict.useOurs', GitConflictChoice.ours),
                btn('git.conflict.useTheirs', GitConflictChoice.theirs),
                btn('git.conflict.useBoth', GitConflictChoice.both),
                ReevButton(
                  label: s.t('git.conflict.edit'),
                  variant: h.choice == GitConflictChoice.manual
                      ? ReevButtonVariant.primary
                      : ReevButtonVariant.secondary,
                  onPressed: widget.busy
                      ? null
                      : () => setState(() => _editing = !_editing),
                ),
              ],
            ),
            if (_editing) ...[
              const SizedBox(height: 4),
              TextField(
                controller: _text,
                textDirection: TextDirection.ltr,
                minLines: 3,
                maxLines: 12,
                style: t.monoBase.copyWith(color: colors.foreground),
                decoration: InputDecoration(
                  border: OutlineInputBorder(
                    borderRadius: context.shape.lgRadius,
                    borderSide: BorderSide(color: colors.inputBorder),
                  ),
                ),
              ),
              Align(
                alignment: AlignmentDirectional.centerEnd,
                child: ReevButton(
                  label: s.t('git.conflict.applyManual'),
                  onPressed: widget.busy
                      ? null
                      : () {
                          widget.onChoose(
                            GitConflictChoice.manual,
                            manual: _text.text,
                          );
                          setState(() => _editing = false);
                        },
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
