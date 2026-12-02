import 'dart:ui' show Color;

import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

Color _over(Color fg, Color bg) {
  final a = fg.a;
  return Color.from(
    alpha: 1,
    red: fg.r * a + bg.r * (1 - a),
    green: fg.g * a + bg.g * (1 - a),
    blue: fg.b * a + bg.b * (1 - a),
  );
}

/// Kit-wide icon/indicator audit (WCAG non-text 3:1) on page and card
/// backgrounds, both themes. Colors the kits paint as icons, dots, cursors.
void main() {
  for (final (name, c) in [
    ('zaiLight', ReevColors.zaiLight),
    ('zaiDark', ReevColors.zaiDark),
  ]) {
    group(name, () {
      final icons = <String, Color>{
        'foregroundSubtle': c.foregroundSubtle,
        'success': c.success,
        'destructive': c.destructive,
        'iconBlue': c.iconBlue,
        'brand': c.brand,
        'primary': c.primary,
        'reevAccentOn': reevAccentOn(c, c.background),
      };
      for (final bgName in ['background', 'card']) {
        final bg = bgName == 'card' ? c.card : c.background;
        for (final e in icons.entries) {
          test('${e.key} icon on $bgName >= 3:1', () {
            final r = reevContrast(_over(e.value, bg), bg);
            expect(
              r,
              greaterThanOrEqualTo(3.0),
              reason: '${e.key} on $bgName: ${r.toStringAsFixed(2)}:1',
            );
          });
        }
        // warning and purple are only used through reevLegibleOn / badges.
        test('warning corrected icon on $bgName >= 3:1', () {
          final f = reevLegibleOn(c.warning, bg, c.foreground, min: 3.0);
          expect(reevContrast(f, bg), greaterThanOrEqualTo(3.0));
        });
      }
    });
  }
}
