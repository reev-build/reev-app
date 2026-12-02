import 'package:material_ui/material_ui.dart';

import 'diff_list.dart';
import 'diff_model.dart';
import 'diff_style.dart';
import 'patch_planner.dart';

class LightweightDiffLineParts {
  const LightweightDiffLineParts(this.content, this.kind, this.marker, this.raw);
  final String content;
  final DiffLineKind kind;
  final String marker;
  final String raw;
}

/// Port of getLightweightDiffLineParts.
LightweightDiffLineParts lightweightDiffLineParts(String line) {
  final content = patchPreviewLineContent(line);
  if (line.startsWith('+')) return LightweightDiffLineParts(content, DiffLineKind.added, '+', line);
  if (line.startsWith('-')) return LightweightDiffLineParts(content, DiffLineKind.removed, '-', line);
  if (line.startsWith(' ')) return LightweightDiffLineParts(content, DiffLineKind.context, ' ', line);
  return LightweightDiffLineParts(content, DiffLineKind.context, '', line);
}

/// Lightweight unified-diff preview: row background, 3px bar and colored line
/// numbers only. Line numbers are the row index (as in the original, they are
/// not source line numbers).
class ReevLightweightDiffPreview extends StatelessWidget {
  const ReevLightweightDiffPreview({
    super.key,
    required this.lines,
    this.fontSize = 12,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.shrinkWrap = false,
    this.style = ReevDiffStyle.original,
    this.labels = const ReevDiffLabels(),
    this.spanBuilder,
    this.background,
    this.onRowLongPress,
  });
  final List<String> lines;
  final double fontSize;
  final bool showLineNumbers;
  final bool wrapLongLines;
  final bool shrinkWrap;
  final ReevDiffStyle style;
  final ReevDiffLabels labels;
  final ReevDiffSpanBuilder? spanBuilder;
  final Color? background;
  final ReevDiffRowLongPress? onRowLongPress;

  @override
  Widget build(BuildContext context) {
    final items = <DiffItem>[];
    for (var i = 0; i < lines.length; i++) {
      final omitted = parseTruncatedMarkerOmittedLineCount(lines[i]);
      if (omitted != null) {
        items.add(DiffNoteItem(labels.truncatedLines(omitted)));
        continue;
      }
      final p = lightweightDiffLineParts(lines[i]);
      items.add(DiffRowItem(kind: p.kind, content: p.content, number: i + 1));
    }
    return DiffListView(
      items: items,
      fontSize: fontSize,
      showLineNumbers: showLineNumbers,
      wrapLongLines: wrapLongLines,
      shrinkWrap: shrinkWrap,
      style: style,
      spanBuilder: spanBuilder,
      background: background,
      onRowLongPress: onRowLongPress,
      lineA11y: labels.lineA11y,
    );
  }
}
