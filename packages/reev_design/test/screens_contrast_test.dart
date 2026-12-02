import 'dart:ui' show Color;

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

Color composite(Color fg, Color bg) {
  final a = fg.a;
  return Color.from(
    alpha: 1,
    red: fg.r * a + bg.r * (1 - a),
    green: fg.g * a + bg.g * (1 - a),
    blue: fg.b * a + bg.b * (1 - a),
  );
}

/// Light-theme contrast audit for the screen kits (usage, rewind, subagents,
/// automations, integrations/managers, notifications, quota). Token-level
/// pairs live in contrast_test.dart; this file audits the composites the
/// kits actually paint, after the call-site corrections the kits apply
/// (reevLegibleText for subtle text tokens, reevLegibleOn for status icons
/// and badge labels). Tokens themselves stay bit-identical with the web.
///
/// Thresholds: body text 4.5:1 (WCAG AA), icons and control indicators 3:1.
void main() {
  group('screen kit light-theme composites (zaiLight)', () {
    const c = ReevColors.zaiLight;
    final fg = c.foreground;
    final bg = c.background;

    Color legible(Color color, {double min = 4.5}) =>
        reevLegibleText(color, bg, fg, min: min);
    Color legibleOn(Color color, Color on, {double min = 3.0}) =>
        reevLegibleOn(color, on, fg, min: min);

    final bannerBg = composite(c.warning.withValues(alpha: 0.12), bg);
    Color badgeFg(Color surface, Color surfaceFg) {
      final eff = composite(surface, bg);
      return reevLegibleOn(composite(surfaceFg, surface), eff, fg);
    }

    final textPairs = <String, (Color, Color)>{
      'name/title foreground on card': (fg, c.card),
      'body foreground on background': (fg, bg),
      'secondary (corrected foregroundSubtle)': (
        legible(c.foregroundSubtle),
        bg,
      ),
      'detail (corrected foregroundSubtlest)': (
        legible(c.foregroundSubtlest),
        bg,
      ),
      'badge success label': (
        badgeFg(c.successSurface, c.successSurfaceForeground),
        composite(c.successSurface, bg),
      ),
      'badge warning label': (
        badgeFg(c.warningSurface, c.warningSurfaceForeground),
        composite(c.warningSurface, bg),
      ),
      'badge destructive label': (
        badgeFg(c.destructiveSurface, c.destructiveSurfaceForeground),
        composite(c.destructiveSurface, bg),
      ),
      'badge progress label': (
        badgeFg(c.progressSurface, c.progressSurfaceForeground),
        composite(c.progressSurface, bg),
      ),
      'badge idle label': (
        badgeFg(c.idleTaskSurface, c.idleTask),
        composite(c.idleTaskSurface, bg),
      ),
      'offline banner text': (fg, bannerBg),
      'quota banner text (success tint)': (
        fg,
        composite(c.success.withValues(alpha: 0.10), bg),
      ),
      'quota banner text (warning tint)': (
        fg,
        composite(c.warning.withValues(alpha: 0.10), bg),
      ),
      'quota banner text (destructive tint)': (
        fg,
        composite(c.destructive.withValues(alpha: 0.10), bg),
      ),
    };

    final iconPairs = <String, (Color, Color)>{
      'offline banner icon (corrected)': (
        legibleOn(c.warning, bannerBg),
        bannerBg,
      ),
      'model picker check (primary)': (c.primary, bg),
      'unread dot (iconBlue)': (c.iconBlue, c.card),
      'quota icon warning on tint (corrected)': (
        legibleOn(c.warning, composite(c.warning.withValues(alpha: 0.10), bg)),
        composite(c.warning.withValues(alpha: 0.10), bg),
      ),
    };

    for (final entry in textPairs.entries) {
      test('${entry.key} >= 4.5:1', () {
        final ratio = reevContrast(entry.value.$1, entry.value.$2);
        expect(
          ratio,
          greaterThanOrEqualTo(4.5),
          reason: '${entry.key}: ${ratio.toStringAsFixed(2)}:1',
        );
      });
    }
    for (final entry in iconPairs.entries) {
      test('${entry.key} >= 3:1', () {
        final ratio = reevContrast(entry.value.$1, entry.value.$2);
        expect(
          ratio,
          greaterThanOrEqualTo(3.0),
          reason: '${entry.key}: ${ratio.toStringAsFixed(2)}:1',
        );
      });
    }

    // Raw-token findings that motivated the call-site corrections. These are
    // properties of the web-parity tokens; the kits no longer paint them
    // uncorrected. Tracked here so a token change that fixes them upstream
    // is noticed (then the corrections become no-ops).
    test('raw token findings (documented, corrected at call sites)', () {
      expect(
        reevContrast(composite(c.foregroundSubtlest, bg), bg),
        lessThan(4.5),
        reason:
            'foregroundSubtlest raw: web-parity token, corrected by '
            'reevLegibleText at kit text call sites',
      );
      expect(
        reevContrast(c.accent, bg),
        lessThan(3.0),
        reason: 'zaiLight accent is a fill color, not for icons/text',
      );
    });
  });
}
