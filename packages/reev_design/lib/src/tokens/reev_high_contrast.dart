import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'reev_colors.dart';

Color _alphaAtLeast(Color c, int a8) {
  final cur = (c.a * 255).round();
  return cur >= a8 ? c : c.withAlpha(a8);
}

Color _solid(Color over, Color under) => Color.alphaBlend(over, under);

/// Opt-in high-contrast variant of any theme's colors. Default themes keep
/// the original tokens verbatim; this applies the a11y audit's AA fixes:
///
/// - subtle and subtlest foreground alpha raised (light 0xA9, dark 0xA8);
///   do not use subtlest for readable text
/// - light: success, destructive, warning, git colors and iconPurple darkened
///   to reach 4.5:1 text on the light surfaces
/// - dark: the destructive fill becomes #CC4949 so white text on it passes
///   (small destructive TEXT on dark should go through reevLegibleOn)
/// - input borders at least 3:1 against the field and page
/// - translucent surface tokens are flattened over the background
extension ReevHighContrast on ReevColors {
  ReevColors highContrast({required bool dark}) {
    final bg = background;
    final subtleA = dark ? 0xA8 : 0xA9;
    // Input borders: the audit's minimum alpha, then nudged until they reach
    // 3:1 on both the field and the page.
    final borderAlpha = dark ? 0x58 : 0x71;
    Color inputBorderFor(Color base, {int extra = 0}) {
      var c = _alphaAtLeast(base, borderAlpha + extra);
      for (var i = 0; i < 40; i++) {
        final onField = _contrast(_solid(c, input), input);
        final onPage = _contrast(_solid(c, bg), bg);
        if (onField >= 3 && onPage >= 3) break;
        c = c.withAlpha(((c.a * 255).round() + 6).clamp(0, 255));
      }
      return c;
    }

    final flat = {
      for (final t in [background, card, panel, input]) t,
      _solid(surface, bg),
      _solid(selected, bg),
      _solid(hover, bg),
    };
    var subtle = _alphaAtLeast(foregroundSubtle, subtleA);
    // Raise further, if a theme needs it, until subtle text reaches 4.5:1 on
    // every surface it sits on.
    for (var i = 0; i < 40; i++) {
      if (flat.every((s) => _contrast(_solid(subtle, s), s) >= 4.5)) break;
      subtle = subtle.withAlpha(((subtle.a * 255).round() + 4).clamp(0, 255));
    }
    final withSubtle = copyWith(
      foregroundSubtle: subtle,
      foregroundSubtlest: _alphaAtLeast(foregroundSubtlest, subtleA),
      inputBorder: inputBorderFor(inputBorder),
      inputBorderHover: inputBorderFor(inputBorderHover, extra: 0x10),
      inputBorderFocused: inputBorderFor(inputBorderFocused, extra: 0x20),
      // Opaque surfaces.
      surface: _solid(surface, bg),
      selected: _solid(selected, bg),
      hover: _solid(hover, bg),
      cardSelected: _solid(cardSelected, card),
      destructiveSurface: _solid(destructiveSurface, bg),
      successSurface: _solid(successSurface, bg),
      warningSurface: _solid(warningSurface, bg),
      progressSurface: _solid(progressSurface, bg),
      interactionAskSurface: _solid(interactionAskSurface, bg),
      interactionConfirmationSurface: _solid(
        interactionConfirmationSurface,
        bg,
      ),
    );
    if (dark) {
      return withSubtle.copyWith(destructive: const Color(0xFFCC4949));
    }
    // Audit values; a few seed themes have a slightly darker page, so each
    // is darkened further when it still misses 4.5:1 on any surface.
    Color fit(Color c) {
      var x = c;
      for (var i = 0; i < 30; i++) {
        if (flat.every((s) => _contrast(x, s) >= 4.5)) break;
        x = Color.lerp(x, const Color(0xFF000000), 0.04)!;
      }
      return x;
    }

    final green = fit(const Color(0xFF1B7E39));
    final red = fit(const Color(0xFFD02D2D));
    final amber = fit(const Color(0xFFA55B00));
    return withSubtle.copyWith(
      success: green,
      gitAdded: green,
      gitUntracked: green,
      destructive: red,
      gitDeleted: red,
      warning: amber,
      gitModified: amber,
      gitRenamed: fit(const Color(0xFF096BD8)),
      iconPurple: const Color(0xFF7B5CB8),
    );
  }
}

double _lum(Color c) {
  double ch(double v) =>
      v <= 0.03928 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b);
}

double _contrast(Color a, Color b) {
  final l1 = _lum(a), l2 = _lum(b);
  return ((l1 > l2 ? l1 : l2) + 0.05) / ((l1 > l2 ? l2 : l1) + 0.05);
}
