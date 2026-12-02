import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  for (final s in ReevThemes.all) {
    for (final hc in [false, true]) {
      test('diff text on ${s.id}${hc ? " (high contrast)" : ""} >= 4.5:1', () {
        final c = hc ? s.colors.highContrast(dark: s.dark) : s.colors;
        for (final surface in [c.background, c.card]) {
          final addT = c.diffAddedText(surface);
          final remT = c.diffRemovedText(surface);
          expect(reevContrast(addT, surface), greaterThanOrEqualTo(4.5));
          expect(
            reevContrast(addT, c.diffAddedLine(surface)),
            greaterThanOrEqualTo(4.5),
          );
          expect(reevContrast(remT, surface), greaterThanOrEqualTo(4.5));
          expect(
            reevContrast(remT, c.diffRemovedLine(surface)),
            greaterThanOrEqualTo(4.5),
          );
          // Body text over a tinted line stays readable.
          expect(
            reevContrast(c.foreground, c.diffAddedLine(surface)),
            greaterThanOrEqualTo(4.5),
          );
          expect(
            reevContrast(c.foreground, c.diffRemovedLine(surface)),
            greaterThanOrEqualTo(4.5),
          );
        }
      });
    }
  }

  test('diff text keeps the token when it already passes', () {
    final c = ReevThemes.byId('oled').colors;
    expect(c.diffAddedText(), c.diffAdded);
  });

  for (final dark in [true, false]) {
    test('terminal ANSI colors (${dark ? "dark" : "light"}) legible', () {
      final raw = dark
          ? ReevTerminalColors.zaiDark
          : ReevTerminalColors.zaiLight;
      final fixed = raw.legible();
      expect(fixed.worstAnsiContrast, greaterThanOrEqualTo(4.5));
      expect(fixed.terminalBg, raw.terminalBg);
      expect(fixed.terminalFg, raw.terminalFg);
      // Raw tokens stay verbatim and are known to dip below AA.
      expect(raw.worstAnsiContrast, lessThan(4.5));
    });
  }
}
