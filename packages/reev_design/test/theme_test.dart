import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  test('ThemeData carries every extension in both modes', () {
    for (final theme in [ReevTheme.zaiLight(), ReevTheme.zaiDark()]) {
      expect(theme.extension<ReevColors>(), isNotNull);
      expect(theme.extension<ReevDomainColors>(), isNotNull);
      expect(theme.extension<ReevTerminalColors>(), isNotNull);
      expect(theme.extension<ReevTypography>(), isNotNull);
      expect(theme.extension<ReevShape>(), isNotNull);
      expect(theme.extension<ReevElevation>(), isNotNull);
      expect(theme.extension<ReevMotion>(), isNotNull);
      expect(theme.extension<ReevLayout>(), isNotNull);
    }
  });

  test('ColorScheme is mapped from tokens', () {
    final light = ReevTheme.zaiLight();
    expect(light.colorScheme.primary, ReevColors.zaiLight.brand);
    expect(light.colorScheme.error, ReevColors.zaiLight.destructive);
    expect(light.colorScheme.surface, ReevColors.zaiLight.card);
    expect(light.scaffoldBackgroundColor, ReevColors.zaiLight.background);
    final dark = ReevTheme.zaiDark();
    expect(dark.colorScheme.primary, ReevColors.zaiDark.brand);
    expect(dark.brightness, Brightness.dark);
  });

  test('resolve maps system by platform brightness; default mode is dark', () {
    expect(ReevTheme.defaultMode, ReevThemeMode.zaiDark);
    expect(
      ReevTheme.resolve(ReevThemeMode.system, Brightness.dark).brightness,
      Brightness.dark,
    );
    expect(
      ReevTheme.resolve(ReevThemeMode.system, Brightness.light).brightness,
      Brightness.light,
    );
    expect(ReevTheme.persistenceKey, 'zcode-theme');
  });

  test('extension lerp: midpoints between themes', () {
    final mid = ReevColors.zaiLight.lerp(ReevColors.zaiDark, 0.5);
    expect(
      mid.background,
      Color.lerp(
        ReevColors.zaiLight.background,
        ReevColors.zaiDark.background,
        0.5,
      ),
    );
  });

  test('motion honors platform reduced-motion flag', () {
    const m = ReevMotion(reduceMotion: true);
    expect(m.effective(m.base), Duration.zero);
    expect(
      ReevMotion.standard.effective(ReevMotion.standard.base),
      ReevMotion.standard.base,
    );
  });

  test('typography custom uiFontSize propagates into ThemeData', () {
    final theme = ReevTheme.zaiDark(uiFontSize: 18);
    expect(theme.extension<ReevTypography>()!.base.fontSize, 18);
  });
}
