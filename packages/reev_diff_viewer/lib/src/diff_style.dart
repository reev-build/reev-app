import 'package:material_ui/material_ui.dart';

import 'diff_model.dart';
import 'package:reev_design/reev_design.dart';

/// Visual constants copied from lightweight-diff-preview.tsx:
/// row = diff color 14% over transparent, gutter = 18% mixed over background,
/// 3px inset bar, line numbers in the diff color. (A 22% alpha in the
/// original brief was a guess; the original wins, decision: parent.)
class ReevDiffStyle {
  const ReevDiffStyle({
    this.rowAlpha = 0.14,
    this.gutterAlpha = 0.18,
    this.wordAlpha = 0.34,
    this.barWidth = 3,
    this.gutterWidth = 48,
    this.codePadding = 12,
    this.separatorInset = 64,
  });
  final double rowAlpha;
  final double gutterAlpha;
  final double wordAlpha;
  final double barWidth;
  final double gutterWidth;
  final double codePadding;
  final double separatorInset;

  static const original = ReevDiffStyle();

  Color rowColor(Color diff) => diff.withValues(alpha: rowAlpha);
  Color wordColor(Color diff) => diff.withValues(alpha: wordAlpha);
  Color gutterColor(Color diff, Color background) =>
      Color.alphaBlend(diff.withValues(alpha: gutterAlpha), background);
}

/// Optional syntax highlighting hook (shiki in the original). Return null to
/// render plain text.
typedef ReevDiffSpanBuilder = List<InlineSpan>? Function(
    String content, int index, TextStyle base);

/// Localizable labels. Defaults mirror the English messages.
class ReevDiffLabels {
  const ReevDiffLabels({
    this.truncatedLines = _truncated,
    this.unmodifiedLines = _unmodified,
    this.lineA11y,
  });
  final String Function(int count) truncatedLines;
  final String Function(int count) unmodifiedLines;

  /// Optional screen-reader label for a rendered line, given its kind and
  /// content (without the +/-/space marker). When null the content itself
  /// is the label.
  final String Function(DiffLineKind kind, String content)? lineA11y;
  static String _truncated(int n) => '$n lines omitted';
  static String _unmodified(int n) => n == 1 ? '1 unmodified line' : '$n unmodified lines';
}

TextStyle reevDiffTextStyle(BuildContext context, double fontSize,
    {Color? color}) {
  final c = context.colors;
  return context.typography.monoBase.copyWith(
    fontSize: fontSize,
    height: 1.625, // leading-relaxed
    color: color ?? c.foreground,
  );
}
