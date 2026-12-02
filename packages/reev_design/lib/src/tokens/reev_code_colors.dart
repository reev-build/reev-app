import 'package:material_ui/material_ui.dart';

import 'reev_legible.dart';
import 'reev_colors.dart';
import 'reev_terminal_colors.dart';

/// Diff and terminal readability helpers. The raw tokens stay verbatim (the
/// Zai values are the web's); small text drawn from them goes through these
/// so every one of the 26 themes reaches 4.5:1 on the surface it sits on.
///
/// Audit of the raw tokens (test/code_colors_test.dart prints the numbers):
/// light themes: diff add/remove text is 3.2-3.7:1 on its 14% tinted line;
/// dark: nord-dark, dusk, dim and solar-dark drop below 4.5:1 on the tint;
/// terminal (light): yellow, cyan, white, magenta, blue are 2.1-3.6:1;
/// terminal (dark): black is 1.5:1, magenta and bright-black are ~3.9:1.
abstract final class ReevDiff {
  /// Alpha of the added/removed line tint over the page.
  static const double tintAlpha = 0.14;
}

extension ReevCodeColors on ReevColors {
  /// Background of an added line over [surface] (default: the page).
  Color diffAddedLine([Color? surface]) => Color.alphaBlend(
    diffAdded.withValues(alpha: ReevDiff.tintAlpha),
    surface ?? background,
  );

  /// Background of a removed line over [surface] (default: the page).
  Color diffRemovedLine([Color? surface]) => Color.alphaBlend(
    diffRemoved.withValues(alpha: ReevDiff.tintAlpha),
    surface ?? background,
  );

  /// Added-text color that reads at 4.5:1 on both the bare surface and its
  /// tinted line.
  Color diffAddedText([Color? surface]) {
    final s = surface ?? background;
    return reevLegibleOn(
      reevLegibleOn(diffAdded, s, foreground),
      diffAddedLine(s),
      foreground,
    );
  }

  /// Removed-text color that reads at 4.5:1 on both the bare surface and its
  /// tinted line.
  Color diffRemovedText([Color? surface]) {
    final s = surface ?? background;
    return reevLegibleOn(
      reevLegibleOn(diffRemoved, s, foreground),
      diffRemovedLine(s),
      foreground,
    );
  }
}

extension ReevTerminalReadability on ReevTerminalColors {
  /// A copy whose ANSI text colors reach [min]:1 on [terminalBg] (nudged
  /// toward [terminalFg]). Mirrors xterm's `minimumContrastRatio`; use
  /// this when the terminal widget has no such option. Background/cursor/
  /// selection colors are unchanged.
  ReevTerminalColors legible({double min = 4.5}) {
    Color fix(Color c) => reevLegibleOn(c, terminalBg, terminalFg, min: min);
    return copyWith(
      terminalBlack: fix(terminalBlack),
      terminalRed: fix(terminalRed),
      terminalGreen: fix(terminalGreen),
      terminalYellow: fix(terminalYellow),
      terminalBlue: fix(terminalBlue),
      terminalMagenta: fix(terminalMagenta),
      terminalCyan: fix(terminalCyan),
      terminalWhite: fix(terminalWhite),
      terminalBrightBlack: fix(terminalBrightBlack),
      terminalBrightRed: fix(terminalBrightRed),
      terminalBrightGreen: fix(terminalBrightGreen),
      terminalBrightYellow: fix(terminalBrightYellow),
      terminalBrightBlue: fix(terminalBrightBlue),
      terminalBrightMagenta: fix(terminalBrightMagenta),
      terminalBrightCyan: fix(terminalBrightCyan),
      terminalBrightWhite: fix(terminalBrightWhite),
    );
  }

  /// Contrast of the worst ANSI text color against [terminalBg].
  double get worstAnsiContrast {
    final all = [
      terminalBlack,
      terminalRed,
      terminalGreen,
      terminalYellow,
      terminalBlue,
      terminalMagenta,
      terminalCyan,
      terminalWhite,
      terminalBrightBlack,
      terminalBrightRed,
      terminalBrightGreen,
      terminalBrightYellow,
      terminalBrightBlue,
      terminalBrightMagenta,
      terminalBrightCyan,
      terminalBrightWhite,
    ];
    return all
        .map((c) => reevContrast(c, terminalBg))
        .reduce((a, b) => a < b ? a : b);
  }
}
