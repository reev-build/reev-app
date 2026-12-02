import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../controllers.dart';
import '../strings.dart';
import 'common.dart';
import 'graph.dart';

/// Mobile history: a plain commit list (one pill strip per commit) over the
/// same data as the graph. Tap opens the commit detail in a sheet.
class GitHistoryView extends StatelessWidget {
  const GitHistoryView({super.key, required this.controller});
  final GitGraphController controller;

  @override
  Widget build(BuildContext context) {
    final strings = GitStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        if (controller.errorMessage != null) {
          return Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
            child: GitNotice(
              message: controller.errorMessage!,
              destructive: true,
            ),
          );
        }
        if (controller.loading) {
          return const Padding(
            padding: EdgeInsetsDirectional.all(ReevSpacing.s6),
            child: Center(child: GitSpinner()),
          );
        }
        if (controller.commits.isEmpty) {
          return Padding(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s6),
            child: Center(
              child: Text(
                strings.t('git.history.empty'),
                style: t.base.copyWith(color: colors.foregroundSubtle),
              ),
            ),
          );
        }
        return ReevPillList(
          label: strings.t('git.history.title'),
          children: [
            for (final c in controller.commits)
              ReevPillRow(
                title: c.subject.isEmpty ? _short(c.hash) : c.subject,
                selected: c.hash == controller.selectedHash,
                subtitle: [
                  _short(c.hash),
                  if ((c.authorName ?? '').isNotEmpty) c.authorName!,
                  strings.commitTime(c.authoredAtMs),
                ].where((e) => e.isNotEmpty).join('  '),
                badge: c.refs.isEmpty
                    ? null
                    : GitDetailRefChip(ref: c.refs.first),
                onTap: () {
                  controller.select(c.hash);
                  showReevSheet<void>(
                    context: context,
                    builder: (_) => ReevSheet(
                      child: GitGraphCommitDetail(commit: c, strings: strings),
                    ),
                  );
                },
              ),
            if (controller.hasMore)
              Padding(
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s2),
                child: Center(
                  child: ReevButton(
                    label: strings.t(
                      controller.loadingMore
                          ? 'gitGraph.loadMore.loading'
                          : 'gitGraph.loadMore',
                    ),
                    variant: ReevButtonVariant.secondary,
                    size: ReevButtonSize.compact,
                    onPressed: controller.loadingMore
                        ? null
                        : controller.loadMore,
                  ),
                ),
              ),
          ],
        );
      },
    );
  }

  static String _short(String h) => h.length > 7 ? h.substring(0, 7) : h;
}
