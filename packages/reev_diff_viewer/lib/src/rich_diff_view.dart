import 'package:material_ui/material_ui.dart';

import 'content_diff.dart';
import 'diff_list.dart';
import 'diff_model.dart';
import 'diff_style.dart';
import 'word_diff.dart';

enum ReevHunkSeparators { lineInfo, simple }

/// Rich unified diff (the @pierre/diffs path of the original): "bars"
/// indicators, word-alt intra-line highlight, line-info or simple hunk
/// separators. With [content] (before/after pair) gaps are expandable on tap;
/// patch-only input uses [ReevHunkSeparators.simple] semantics like the
/// original PatchDiff.
class ReevRichDiffView extends StatefulWidget {
  const ReevRichDiffView.file({
    super.key,
    required DiffFile this.file,
    this.fontSize = 12,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.shrinkWrap = false,
    this.separators = ReevHunkSeparators.simple,
    this.style = ReevDiffStyle.original,
    this.labels = const ReevDiffLabels(),
    this.spanBuilder,
    this.background,
    this.onRowLongPress,
  }) : content = null;

  const ReevRichDiffView.contents({
    super.key,
    required ContentDiff this.content,
    this.fontSize = 12,
    this.showLineNumbers = true,
    this.wrapLongLines = false,
    this.shrinkWrap = false,
    this.separators = ReevHunkSeparators.lineInfo,
    this.style = ReevDiffStyle.original,
    this.labels = const ReevDiffLabels(),
    this.spanBuilder,
    this.background,
    this.onRowLongPress,
  }) : file = null;

  final DiffFile? file;
  final ContentDiff? content;
  final double fontSize;
  final bool showLineNumbers;
  final bool wrapLongLines;
  final bool shrinkWrap;
  final ReevHunkSeparators separators;
  final ReevDiffStyle style;
  final ReevDiffLabels labels;
  final ReevDiffSpanBuilder? spanBuilder;
  final Color? background;
  final ReevDiffRowLongPress? onRowLongPress;

  @override
  State<ReevRichDiffView> createState() => _ReevRichDiffViewState();
}

class _ReevRichDiffViewState extends State<ReevRichDiffView> {
  final _expanded = <int>{};

  List<DiffItem> _rowsFor(List<DiffLine> lines) {
    final out = <DiffItem>[];
    var i = 0;
    while (i < lines.length) {
      final l = lines[i];
      if (l.kind == DiffLineKind.removed) {
        var r = i;
        while (r < lines.length && lines[r].kind == DiffLineKind.removed) {
          r++;
        }
        var a = r;
        while (a < lines.length && lines[a].kind == DiffLineKind.added) {
          a++;
        }
        final removed = lines.sublist(i, r), added = lines.sublist(r, a);
        for (var k = 0; k < removed.length; k++) {
          List<WordSpan>? w;
          if (k < added.length) w = wordDiff(removed[k].content, added[k].content).$1;
          out.add(DiffRowItem(
              kind: DiffLineKind.removed,
              content: removed[k].content,
              number: removed[k].displayNumber,
              words: w));
        }
        for (var k = 0; k < added.length; k++) {
          List<WordSpan>? w;
          if (k < removed.length) w = wordDiff(removed[k].content, added[k].content).$2;
          out.add(DiffRowItem(
              kind: DiffLineKind.added,
              content: added[k].content,
              number: added[k].displayNumber,
              words: w));
        }
        i = a;
      } else {
        out.add(DiffRowItem(
            kind: l.kind, content: l.content, number: l.displayNumber));
        i++;
      }
    }
    return out;
  }

  List<DiffItem> _items() {
    final file = widget.file ?? widget.content!.file;
    final cd = widget.content;
    final items = <DiffItem>[];
    var prevOldEnd = 1; // next old line after previous hunk
    var prevNewEnd = 1;
    for (var h = 0; h < file.hunks.length; h++) {
      final hunk = file.hunks[h];
      final gap = hunk.oldStart - prevOldEnd;
      if (gap > 0 && (h > 0 || cd != null || hunk.oldStart > 1)) {
        if (widget.separators == ReevHunkSeparators.lineInfo) {
          if (cd != null && _expanded.contains(h)) {
            for (var k = 0; k < gap; k++) {
              final oi = prevOldEnd - 1 + k;
              items.add(DiffRowItem(
                  kind: DiffLineKind.context,
                  content: cd.oldLines[oi],
                  number: prevNewEnd + k));
            }
          } else {
            items.add(DiffSeparatorItem(
              widget.labels.unmodifiedLines(gap),
              onTap: cd == null ? null : () => setState(() => _expanded.add(h)),
            ));
          }
        } else if (h > 0) {
          items.add(const DiffSimpleSeparatorItem());
        }
      }
      items.addAll(_rowsFor(hunk.lines));
      prevOldEnd = hunk.oldStart + hunk.oldCount;
      prevNewEnd = hunk.newStart + hunk.newCount;
    }
    if (cd != null && widget.separators == ReevHunkSeparators.lineInfo) {
      final tail = cd.oldLines.length - (prevOldEnd - 1);
      if (tail > 0 && file.hunks.isNotEmpty) {
        const key = -1;
        if (_expanded.contains(key)) {
          for (var k = 0; k < tail; k++) {
            items.add(DiffRowItem(
                kind: DiffLineKind.context,
                content: cd.oldLines[prevOldEnd - 1 + k],
                number: prevNewEnd + k));
          }
        } else {
          items.add(DiffSeparatorItem(widget.labels.unmodifiedLines(tail),
              onTap: () => setState(() => _expanded.add(key))));
        }
      }
    }
    return items;
  }

  @override
  Widget build(BuildContext context) => DiffListView(
        items: _items(),
        fontSize: widget.fontSize,
        showLineNumbers: widget.showLineNumbers,
        wrapLongLines: widget.wrapLongLines,
        shrinkWrap: widget.shrinkWrap,
        style: widget.style,
        spanBuilder: widget.spanBuilder,
        background: widget.background,
        onRowLongPress: widget.onRowLongPress,
        lineA11y: widget.labels.lineA11y,
      );
}
