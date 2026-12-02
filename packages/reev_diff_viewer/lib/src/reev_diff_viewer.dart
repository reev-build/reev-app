import 'package:material_ui/material_ui.dart';

import 'content_diff.dart';
import 'diff_list.dart';
import 'diff_style.dart';
import 'lightweight_diff_preview.dart';
import 'patch_parser.dart';
import 'patch_planner.dart';
import 'rich_diff_view.dart';

/// Diff viewer entry point. Patch input goes through the original's safety
/// planner: a bounded single-file patch renders rich, anything else renders
/// through the lightweight preview. Before/after content input renders rich
/// with expandable unmodified-line separators.
class ReevDiffViewer extends StatelessWidget {
  const ReevDiffViewer.patch({
    super.key,
    required String this.patch,
    this.fontSize = 12,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.shrinkWrap = false,
    this.style = ReevDiffStyle.original,
    this.labels = const ReevDiffLabels(),
    this.spanBuilder,
    this.onRowLongPress,
  })  : before = null,
        after = null,
        path = null;

  const ReevDiffViewer.contents({
    super.key,
    required String this.before,
    required String this.after,
    this.path,
    this.fontSize = 12,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.shrinkWrap = false,
    this.style = ReevDiffStyle.original,
    this.labels = const ReevDiffLabels(),
    this.spanBuilder,
    this.onRowLongPress,
  }) : patch = null;

  final String? patch;
  final String? before;
  final String? after;
  final String? path;
  final double fontSize;
  final bool showLineNumbers;
  final bool wrapLongLines;
  final bool shrinkWrap;
  final ReevDiffStyle style;
  final ReevDiffLabels labels;
  final ReevDiffSpanBuilder? spanBuilder;
  final ReevDiffRowLongPress? onRowLongPress;

  @override
  Widget build(BuildContext context) {
    if (patch != null) {
      final plan = planDiffPreview(patch!);
      if (plan is PlainTextDiffPlan) {
        return ReevLightweightDiffPreview(
          lines: plan.lines,
          fontSize: fontSize,
          showLineNumbers: showLineNumbers,
          wrapLongLines: wrapLongLines,
          shrinkWrap: shrinkWrap,
          style: style,
          labels: labels,
          spanBuilder: spanBuilder,
          onRowLongPress: onRowLongPress,
        );
      }
      return ReevRichDiffView.file(
        file: parseUnifiedPatch(patch!).first,
        fontSize: fontSize,
        showLineNumbers: showLineNumbers,
        wrapLongLines: wrapLongLines,
        shrinkWrap: shrinkWrap,
        style: style,
        labels: labels,
        spanBuilder: spanBuilder,
        onRowLongPress: onRowLongPress,
      );
    }
    return ReevRichDiffView.contents(
      content: diffContents(before!, after!, path: path),
      fontSize: fontSize,
      showLineNumbers: showLineNumbers,
      wrapLongLines: wrapLongLines,
      shrinkWrap: shrinkWrap,
      style: style,
      labels: labels,
      spanBuilder: spanBuilder,
      onRowLongPress: onRowLongPress,
    );
  }
}
