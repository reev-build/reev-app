import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

import '../display.dart';
import '../models.dart';
import '../strings.dart';

/// Localized "N lines omitted" / "N unmodified lines" for the diff viewer.
ReevDiffLabels gitDiffLabels(GitStrings s) => ReevDiffLabels(
  truncatedLines: s.omittedLines,
  unmodifiedLines: s.unmodifiedLines,
);

/// What the expanded card shows for a file (loading / diff / fallback).
class GitDiffBody extends StatelessWidget {
  const GitDiffBody({
    super.key,
    required this.diff,
    required this.loading,
    required this.strings,
  });
  final GitDiffResult? diff;
  final bool loading;
  final GitStrings strings;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    if (loading) {
      return Padding(
        padding: const EdgeInsetsDirectional.symmetric(vertical: 16),
        child: Center(
          child: Text(
            strings.t('common.loading'),
            style: t.base.copyWith(color: colors.foregroundSubtle),
          ),
        ),
      );
    }
    final d = diff;
    if (d != null &&
        d.availability == GitDiffAvailability.patch &&
        d.patch != null &&
        d.patch!.isNotEmpty) {
      return ReevDiffViewer.patch(
        patch: d.patch!,
        labels: gitDiffLabels(strings),
        shrinkWrap: true,
      );
    }
    if (d != null &&
        d.availability == GitDiffAvailability.patch &&
        d.beforeContent != null &&
        d.afterContent != null) {
      return ReevDiffViewer.contents(
        before: d.beforeContent!,
        after: d.afterContent!,
        path: d.path,
        labels: gitDiffLabels(strings),
        shrinkWrap: true,
      );
    }
    return Padding(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 16,
        vertical: 12,
      ),
      child: Text(
        strings.t(
          gitDiffFallbackMessageId(
            d?.availability ?? GitDiffAvailability.unavailable,
          ),
        ),
        style: t.base.copyWith(color: colors.foregroundSubtle),
      ),
    );
  }
}
