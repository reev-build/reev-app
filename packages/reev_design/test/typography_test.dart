import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';

/// The UI scale derives from one user-scalable base (web --ui-font-size).
/// Defaults at 14 px per foundations 2.1.
void main() {
  sansFamilyRegression();
  noNullFamilyRegression();
  final t = ReevTypography.fromUiFontSize(14);

  test('default scale matches the web table', () {
    expect(t.settingsTitleLg.fontSize, 30);
    expect(t.settingsTitleLg.height, 1.2);
    expect(t.settingsTitle.fontSize, 24);
    expect(t.settingsTitle.height, closeTo(4 / 3, 1e-9));
    expect(t.xl.fontSize, 18);
    expect(t.lg.fontSize, 16);
    expect(t.base.fontSize, 14);
    expect(t.caption.fontSize, 13);
    expect(t.sm.fontSize, 12);
    expect(t.xs.fontSize, 10);
    expect(t.x2s.fontSize, 9);
    expect(t.mobileInputSafe.fontSize, 16);
  });

  test('scale follows the user setting', () {
    final big = ReevTypography.fromUiFontSize(18);
    expect(big.base.fontSize, 18);
    expect(big.settingsTitle.fontSize, 28);
    expect(
      big.mobileInputSafe.fontSize,
      16,
      reason: 'fixed 16 regardless of setting',
    );
  });

  test('body line heights leave room for Arabic descenders (rule 6.8)', () {
    for (final s in [t.base, t.caption, t.sm, t.monoBase]) {
      expect(s.height, greaterThanOrEqualTo(1.3));
    }
  });

  test('mono stack keeps the web families and adds Arabic fallback', () {
    expect(t.monoBase.fontFamily, 'packages/reev_design/monospace');
    expect(
      t.monoBase.fontFamilyFallback,
      contains('packages/reev_design/Noto Sans Arabic'),
    );
    expect(ReevTypography.sansFallback, contains('Noto Sans Arabic'));
  });

  test('wf label tracking is 0.09em', () {
    expect(ReevTypography.wfLabelTracking(12), closeTo(1.08, 1e-9));
  });
}

// Regression: the bundled sans family must actually be applied (it was
// declared but never set, so Android would have fallen back to Roboto).
void sansFamilyRegression() {
  test('theme and every scale step use bundled Noto Sans', () {
    final t = ReevTheme.zaiDark();
    expect(
      t.textTheme.bodyMedium!.fontFamily,
      'packages/reev_design/Noto Sans',
    );
    final ty = ReevTypography.fromUiFontSize(14);
    for (final s in [ty.xl, ty.lg, ty.base, ty.sm]) {
      expect(s.fontFamily, 'packages/reev_design/Noto Sans');
      expect(
        s.fontFamilyFallback,
        contains('packages/reev_design/Noto Sans Arabic'),
      );
    }
    expect(ty.monoBase.fontFamily, 'packages/reev_design/monospace');
  });
}

void noNullFamilyRegression() {
  test('no style carries the package prefix without a real family', () {
    final ty = ReevTypography.fromUiFontSize(14);
    for (final s in [
      ty.xl,
      ty.lg,
      ty.base,
      ty.caption,
      ty.sm,
      ty.xs,
      ty.x2s,
      ty.mobileInputSafe,
      ty.monoBase,
      ty.settingsTitle,
      ty.settingsTitleLg,
    ]) {
      expect(s.fontFamily, isNotNull);
      expect(s.fontFamily, isNot(contains('null')));
    }
  });
}
