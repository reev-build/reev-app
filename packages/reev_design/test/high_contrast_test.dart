import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

double _lum(Color c) {
  double ch(double v) =>
      v <= 0.03928 ? v / 12.92 : math.pow((v + 0.055) / 1.055, 2.4).toDouble();
  return 0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b);
}

double _ratio(Color fg, Color bg) {
  final f = Color.alphaBlend(fg, Color.alphaBlend(bg, const Color(0xFF000000)));
  final b = Color.alphaBlend(bg, const Color(0xFF000000));
  final l1 = _lum(f), l2 = _lum(b);
  return ((l1 > l2 ? l1 : l2) + 0.05) / ((l1 > l2 ? l2 : l1) + 0.05);
}

void main() {
  final specs = <(String, ReevColors, bool)>[
    ('zai-light', ReevColors.zaiLight, false),
    ('zai-dark', ReevColors.zaiDark, true),
    for (final s in ReevThemes.all) (s.id, s.colors, s.dark),
  ];
  for (final (id, base, dark) in specs) {
    test('high contrast $id passes the audit pairs', () {
      final c = base.highContrast(dark: dark);
      final text = <String, (Color, Color)>{
        'foreground/background': (c.foreground, c.background),
        'foreground/card': (c.foreground, c.card),
        'foreground/surface': (c.foreground, c.surface),
        'foreground/panel': (c.foreground, c.panel),
        'foreground/popover': (c.foreground, c.popover),
        'foreground/input': (c.foreground, c.input),
        'foreground/selected': (c.foreground, c.selected),
        'foreground/hover': (c.foreground, c.hover),
        'subtle/background': (c.foregroundSubtle, c.background),
        'subtle/card': (c.foregroundSubtle, c.card),
        'subtle/panel': (c.foregroundSubtle, c.panel),
        'subtle/input': (c.foregroundSubtle, c.input),
        'subtle/surface': (c.foregroundSubtle, c.surface),
        'primaryForeground/primary': (c.primaryForeground, c.primary),
        'destructiveForeground/destructive': (
          c.destructiveForeground,
          c.destructive,
        ),
        'successForeground/success': (c.successForeground, c.success),
        'destructiveSurface pair': (
          c.destructiveSurfaceForeground,
          c.destructiveSurface,
        ),
        'successSurface pair': (c.successSurfaceForeground, c.successSurface),
        'progressSurface pair': (
          c.progressSurfaceForeground,
          c.progressSurface,
        ),
        if (!dark) ...{
          'destructive/background': (c.destructive, c.background),
          'destructive/card': (c.destructive, c.card),
          'success/background': (c.success, c.background),
          'success/card': (c.success, c.card),
          'gitAdded': (c.gitAdded, c.background),
          'gitDeleted': (c.gitDeleted, c.background),
          'gitModified': (c.gitModified, c.background),
          'gitUntracked': (c.gitUntracked, c.background),
          'gitRenamed': (c.gitRenamed, c.background),
        },
      };
      final fails = <String>[];
      text.forEach((k, v) {
        final r = _ratio(v.$1, v.$2);
        if (r < 4.5) fails.add('$k ${r.toStringAsFixed(2)}');
      });
      final ui = <String, (Color, Color)>{
        'inputBorder/input': (c.inputBorder, c.input),
        'inputBorder/background': (c.inputBorder, c.background),
        'inputBorderFocused/input': (c.inputBorderFocused, c.input),
      };
      ui.forEach((k, v) {
        final r = _ratio(v.$1, v.$2);
        if (r < 3) fails.add('$k ${r.toStringAsFixed(2)}');
      });
      expect(fails, isEmpty, reason: '$id: ${fails.join(', ')}');
      // Surfaces are opaque.
      expect(c.surface.a, 1.0);
      expect(c.hover.a, 1.0);
      expect(c.selected.a, 1.0);
    });
  }

  test('defaults stay verbatim; the variant is opt-in', () {
    final d = ReevTheme.zaiLight().extension<ReevColors>()!;
    expect(d.success, ReevColors.zaiLight.success);
    expect(d.destructive, ReevColors.zaiLight.destructive);
    final h = ReevTheme.zaiLight(highContrast: true).extension<ReevColors>()!;
    expect(
      _lum(h.success),
      lessThanOrEqualTo(_lum(const Color(0xFF1B7E39)) + 1e-6),
    ); // zai-light needs no extra darkening
    expect(
      _lum(h.destructive),
      lessThanOrEqualTo(_lum(const Color(0xFFD02D2D)) + 1e-6),
    );
    expect(
      _lum(h.warning),
      lessThanOrEqualTo(_lum(const Color(0xFFA55B00)) + 1e-6),
    );
    expect(
      _lum(h.gitModified),
      lessThanOrEqualTo(_lum(const Color(0xFFA55B00)) + 1e-6),
    );
    expect(
      _lum(h.gitRenamed),
      lessThanOrEqualTo(_lum(const Color(0xFF096BD8)) + 1e-6),
    );
    final dk = ReevTheme.zaiDark(highContrast: true).extension<ReevColors>()!;
    expect(dk.destructive, const Color(0xFFCC4949));
    expect((dk.foregroundSubtle.a * 255).round(), greaterThanOrEqualTo(0xA8));
    expect((h.foregroundSubtle.a * 255).round(), greaterThanOrEqualTo(0xA9));
    final lib = ReevThemes.build(ReevThemes.all.first, highContrast: true);
    expect(lib.extension<ReevColors>()!.surface.a, 1.0);
  });
}
