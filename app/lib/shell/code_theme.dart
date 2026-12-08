import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_code/reev_code.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

import 'app_state.dart';

/// Appearance > Code themes on the diff surfaces.
///
/// The code viewer takes a palette directly (ReevCodeViewer.palette). The diff
/// renderers take a span builder instead (ReevDiffViewer.spanBuilder), because
/// they lay out their own rows; this is that builder, built from the same
/// palette so the two surfaces cannot drift.
///
/// A line with no tokens returns null, which is the plain-text path the diff
/// surfaces have always rendered, so a theme never changes a line that has
/// nothing to colour. Weights and italics stay the diff's own: only the colours
/// come from the theme.
ReevDiffSpanBuilder codeThemeDiffSpans(CodePalette palette) {
  final highlighter = KeywordHighlighter(const []);
  return (content, index, base) {
    final spans = highlighter.highlightLine(content);
    if (spans.isEmpty) return null;
    final out = <InlineSpan>[];
    var i = 0;
    for (final s in spans) {
      final a = s.start.clamp(0, content.length);
      final b = s.end.clamp(a, content.length);
      if (a > i) {
        out.add(
          TextSpan(
            text: isolateRtlRuns(content.substring(i, a)),
            style: base.copyWith(color: palette.foreground),
          ),
        );
      }
      if (b > a) {
        out.add(
          TextSpan(
            text: isolateRtlRuns(content.substring(a, b)),
            style: base.copyWith(color: codePaletteColor(palette, s.kind)),
          ),
        );
      }
      i = b;
    }
    if (i < content.length) {
      out.add(
        TextSpan(
          text: isolateRtlRuns(content.substring(i)),
          style: base.copyWith(color: palette.foreground),
        ),
      );
    }
    return out;
  };
}

/// The palette the code surfaces should use right now: the light half of the
/// setting in a light app, the dark half in a dark one. One definition, so the
/// viewer and the diffs always agree.
CodePalette activeCodePalette(WidgetRef ref, BuildContext context) =>
    codePaletteForMode(
      light: ref.watch(codeLightThemeProvider),
      dark: ref.watch(codeDarkThemeProvider),
      isDark: Theme.of(context).brightness == Brightness.dark,
    );
