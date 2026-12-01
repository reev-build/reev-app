import 'dart:math' as math;
import 'dart:ui' show Color;

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// WCAG contrast checks (a11y rule 2). Text pairs must reach 4.5:1 in BOTH
/// Zai themes. Decorative tokens (border, foregroundSubtlest) are excluded
/// per the foundations doc and must never carry essential text.
double _lum(Color c) {
  double ch(double v) =>
      v <= 0.04045 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b);
}

Color composite(Color fg, Color bg) {
  final a = fg.a;
  return Color.from(
    alpha: 1,
    red: fg.r * a + bg.r * (1 - a),
    green: fg.g * a + bg.g * (1 - a),
    blue: fg.b * a + bg.b * (1 - a),
  );
}

double contrast(Color a, Color b) {
  final l1 = _lum(a);
  final l2 = _lum(b);
  final hi = l1 > l2 ? l1 : l2;
  final lo = l1 > l2 ? l2 : l1;
  return (hi + 0.05) / (lo + 0.05);
}

void main() {
  for (final (name, colors) in [
    ('zaiLight', ReevColors.zaiLight),
    ('zaiDark', ReevColors.zaiDark),
  ]) {
    group(name, () {
      final pairs = <String, (Color, Color)>{
        'foreground/background': (colors.foreground, colors.background),
        'foreground/card': (colors.foreground, colors.card),
        'foreground/panel': (colors.foreground, colors.panel),
        'foreground/sidebar': (colors.foreground, colors.sidebar),
        'foregroundSubtle/background': (
          composite(colors.foregroundSubtle, colors.background),
          colors.background,
        ),
        'primaryForeground/primary': (colors.primaryForeground, colors.primary),
        'successForeground/success': (colors.successForeground, colors.success),
        'warningForeground/warning': (colors.warningForeground, colors.warning),
        'destructiveForeground/destructive': (
          colors.destructiveForeground,
          colors.destructive,
        ),
        'successSurface pair': (
          composite(colors.successSurfaceForeground, colors.successSurface),
          composite(colors.successSurface, colors.background),
        ),
        'warningSurface pair': (
          composite(colors.warningSurfaceForeground, colors.warningSurface),
          composite(colors.warningSurface, colors.background),
        ),
        'destructiveSurface pair': (
          composite(
            colors.destructiveSurfaceForeground,
            colors.destructiveSurface,
          ),
          composite(colors.destructiveSurface, colors.background),
        ),
        'tooltipForeground/tooltip': (colors.tooltipForeground, colors.tooltip),
        'tooltipTagForeground/tooltipTag': (
          colors.tooltipTagForeground,
          colors.tooltipTag,
        ),
        'progressSurface pair': (
          composite(colors.progressSurfaceForeground, colors.progressSurface),
          composite(colors.progressSurface, colors.background),
        ),
      };
      // Web-parity violations: these exact pairs fail WCAG 4.5:1 in the
      // source styles.css too. Tokens stay bit-identical with the web (the
      // token golden test guards parity), so these are allowlisted with a
      // regression range until the design owner decides to adjust them.
      // Reported upstream as a design-system finding.
      const webParityAllowlist = <String, (double, double)>{
        'zaiLight/successForeground/success': (4.3, 4.5), // 4.41
        'zaiLight/warningForeground/warning': (2.9, 3.1), // 3.00
        'zaiDark/destructiveForeground/destructive': (2.9, 3.1), // 3.03
        'zaiLight/foregroundSubtle/background': (3.9, 4.2), // ~4.06
      };
      for (final entry in pairs.entries) {
        test(entry.key, () {
          final ratio = contrast(entry.value.$1, entry.value.$2);
          final allowed = webParityAllowlist['$name/${entry.key}'];
          if (allowed != null) {
            expect(
              ratio,
              inInclusiveRange(allowed.$1, allowed.$2),
              reason: 'web-parity pair moved: ${ratio.toStringAsFixed(2)}:1',
            );
          } else {
            expect(
              ratio,
              greaterThanOrEqualTo(4.5),
              reason: '${entry.key} contrast ${ratio.toStringAsFixed(2)}:1',
            );
          }
        });
      }
      test('focus border distinguishable from input fill', () {
        final ratio = contrast(
          composite(colors.inputBorderFocused, colors.input),
          colors.input,
        );
        expect(ratio, greaterThan(1.2), reason: 'focus border must be visible');
      });
    });
  }
}
