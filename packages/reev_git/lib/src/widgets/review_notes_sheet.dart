import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../review_notes.dart';
import '../strings.dart';
import 'common.dart';

/// Per-file review-notes list: jump to the line and delete. Read-only sketch
/// scope: everything stays inside [GitReviewNotesController].
Future<void> showGitReviewNotesSheet(
  BuildContext context, {
  required GitReviewNotesController notes,
  required String path,
  void Function(int line)? onJump,
}) {
  final strings = GitStrings.of(context);
  return showReevSheet<void>(
    context: context,
    builder: (ctx) => ReevSheet(
      child: ListenableBuilder(
        listenable: notes,
        builder: (ctx, _) {
          final items = notes.forPath(path);
          final colors = ctx.colors;
          final t = ctx.typography;
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                strings.reviewNotes(items.length),
                style: t.lg.copyWith(color: colors.foreground),
              ),
              const SizedBox(height: ReevSpacing.s2),
              if (items.isEmpty)
                Text(
                  strings.t('git.reviewNote.empty'),
                  style: t.base.copyWith(color: colors.foregroundSubtle),
                )
              else
                ConstrainedBox(
                  constraints: BoxConstraints(
                    maxHeight: MediaQuery.sizeOf(ctx).height * 0.5,
                  ),
                  child: ReevLazyShrinkList.builder(
                    minItemExtent: 52,
                    itemCount: items.length,
                    itemBuilder: (ctx, i) {
                      final n = items[i];
                      return Semantics(
                        button: true,
                        child: ReevFocusRing(
                          child: InkWell(
                            onTap: () {
                              Navigator.of(ctx).pop();
                              if (n.lineNumber != null) {
                                onJump?.call(n.lineNumber!);
                              }
                            },
                            child: Padding(
                              padding: const EdgeInsetsDirectional.symmetric(
                                vertical: ReevSpacing.s1,
                              ),
                              child: Row(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Expanded(
                                    child: Column(
                                      crossAxisAlignment:
                                          CrossAxisAlignment.start,
                                      children: [
                                        if (n.lineNumber != null)
                                          Text(
                                            strings.t('git.reviewNote.line', {
                                              'n': strings.number(
                                                n.lineNumber!,
                                              ),
                                            }),
                                            style: t.xs.copyWith(
                                              color: colors.foregroundSubtlest,
                                            ),
                                          ),
                                        Text(
                                          n.body,
                                          style: t.base.copyWith(
                                            color: colors.foreground,
                                          ),
                                        ),
                                        if (n.lineContent != null)
                                          GitCode(
                                            n.lineContent!,
                                            style: t.xs.copyWith(
                                              color: colors.foregroundSubtle,
                                            ),
                                          ),
                                      ],
                                    ),
                                  ),
                                  IconButton(
                                    tooltip: strings.t(
                                      'git.reviewNote.delete',
                                    ),
                                    constraints: const BoxConstraints(
                                      minWidth: 44,
                                      minHeight: 44,
                                    ),
                                    icon: Icon(
                                      Icons.delete_outline,
                                      color: colors.foregroundSubtle,
                                    ),
                                    onPressed: () => notes.remove(n.id),
                                  ),
                                ],
                              ),
                            ),
                          ),
                        ),
                      );
                    },
                  ),
                ),
            ],
          );
        },
      ),
    ),
  );
}
