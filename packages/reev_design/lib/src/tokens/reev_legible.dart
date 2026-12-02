import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import 'reev_colors.dart';

double _relLum(Color c) {
  double ch(double v) =>
      v <= 0.04045 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b);
}

/// WCAG contrast ratio of two opaque colors.
double reevContrast(Color a, Color b) {
  final l1 = _relLum(a), l2 = _relLum(b);
  return ((l1 > l2 ? l1 : l2) + 0.05) / ((l1 > l2 ? l2 : l1) + 0.05);
}

/// [accent] nudged toward [towards] (usually the foreground) until it reaches
/// [min]:1 against [bg]. Status colors such as the web's light-theme warning
/// are only about 3:1 on white, fine for a rail or icon but not for small
/// text, so text and icons use this and rails keep the raw token.
Color reevLegibleOn(Color accent, Color bg, Color towards, {double min = 4.5}) {
  var c = accent;
  for (var i = 0; i < 20 && reevContrast(c, bg) < min; i++) {
    c = Color.lerp(c, towards, 0.12)!;
  }
  return c;
}

Color _composite(Color fg, Color bg) {
  final a = fg.a;
  return Color.from(
    alpha: 1,
    red: fg.r * a + bg.r * (1 - a),
    green: fg.g * a + bg.g * (1 - a),
    blue: fg.b * a + bg.b * (1 - a),
  );
}

/// Text color corrected for legibility: composites [color] over [bg], and if
/// the pair falls below [min]:1 lerps toward [foreground] until it passes.
/// Returns [color] unchanged when it already passes, so themes whose tokens
/// are already legible render bit-identically. Use for the subtle text
/// tokens: zaiLight foregroundSubtlest is 2.35:1 and foregroundSubtle 4.13:1
/// on the page background, both below WCAG AA for the essential subtitles the
/// screen kits draw with them. Tokens stay bit-identical with the web; the
/// correction happens at the text call site.
Color reevLegibleText(
  Color color,
  Color bg,
  Color foreground, {
  double min = 4.5,
}) {
  if (reevContrast(_composite(color, bg), bg) >= min) return color;
  var c = _composite(color, bg);
  for (var i = 0; i < 20 && reevContrast(c, bg) < min; i++) {
    c = Color.lerp(c, foreground, 0.12)!;
  }
  return c;
}

/// Status-colored tokens that are only 3:1-safe (rails, icons, fills). Small
/// text drawn in one of them is corrected automatically by the shared text
/// widgets ([reevSafeStyle]) so screens cannot regress.
List<Color> _statusTokens(ReevColors c) => [
  c.destructive,
  c.success,
  c.warning,
  c.gitAdded,
  c.gitDeleted,
  c.gitModified,
  c.gitRenamed,
  c.gitUntracked,
  c.iconPurple,
];

/// Returns [style] with its color corrected when it is a raw status token
/// that falls below 4.5:1 on the page or card background. Other colors and
/// null colors pass through untouched.
TextStyle? reevSafeStyle(BuildContext context, TextStyle? style) {
  final color = style?.color;
  if (color == null || color.a < 1) return style;
  final c = context.colors;
  if (!_statusTokens(c).contains(color)) return style;
  var out = color;
  for (final bg in [c.background, c.card]) {
    out = reevLegibleOn(out, bg, c.foreground);
  }
  return out == color ? style : style!.copyWith(color: out);
}

extension ReevLegibleContext on BuildContext {
  /// A status [color] made safe for small text on the page and card.
  Color legibleStatus(Color color) =>
      reevSafeStyle(this, TextStyle(color: color))!.color!;
}

/// Accent for icons, dots and cursors: [ReevColors.accent] when it reaches
/// 3:1 on [bg] (zaiDark), else [ReevColors.iconBlue]. zaiLight accent is a
/// pale fill (#EBF4FF, 1.05:1 on the page) and invisible as an icon.
Color reevAccentOn(ReevColors c, Color bg) =>
    reevContrast(c.accent, bg) >= 3.0 ? c.accent : c.iconBlue;
