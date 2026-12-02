import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../theme/reev_theme_library.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_colors.dart';
import '../tokens/reev_high_contrast.dart';
import '../tokens/reev_spacing.dart';
import 'reev_focus.dart';
import 'reev_glass.dart';
import 'reev_pill_list.dart';
import 'reev_switch.dart';

/// Row density of lists and settings strips. Hit areas never drop below 44.
enum ReevDensity {
  compact(0, 0),
  comfortable(4, 2),
  spacious(8, 4);

  const ReevDensity(this.extraPitch, this.extraGap);

  /// Extra vertical space added to a 44 dp row pitch.
  final double extraPitch;

  /// Extra gap between sections.
  final double extraGap;
}

/// The persisted Appearance choices. Defaults: Zai Dark, normal contrast,
/// 100% font, compact density (the app default).
@immutable
class ReevAppearance {
  const ReevAppearance({
    this.themeId = 'zai-dark',
    this.highContrast = false,
    this.fontScale = 1.0,
    this.density = ReevDensity.compact,
  });

  /// Allowed font scale steps (Settings > Appearance).
  static const fontScaleSteps = <double>[0.85, 1.0, 1.15, 1.3, 1.5];

  final String themeId;
  final bool highContrast;
  final double fontScale;
  final ReevDensity density;

  ReevAppearance copyWith({
    String? themeId,
    bool? highContrast,
    double? fontScale,
    ReevDensity? density,
  }) => ReevAppearance(
    themeId: themeId ?? this.themeId,
    highContrast: highContrast ?? this.highContrast,
    fontScale: fontScale ?? this.fontScale,
    density: density ?? this.density,
  );

  /// The [ThemeData] for these choices.
  ThemeData theme() =>
      ReevThemes.byIdTheme(themeId, highContrast: highContrast);

  /// Applies the font scale on top of the system text scale, so the OS
  /// setting and the in-app setting multiply (capped at 2.0 overall).
  Widget wrap(Widget child) => Builder(
    builder: (context) {
      final mq = MediaQuery.of(context);
      return MediaQuery(
        data: mq.copyWith(
          textScaler: _Multiply(mq.textScaler, fontScale),
          highContrast: mq.highContrast || highContrast,
        ),
        child: child,
      );
    },
  );

  @override
  bool operator ==(Object other) =>
      other is ReevAppearance &&
      other.themeId == themeId &&
      other.highContrast == highContrast &&
      other.fontScale == fontScale &&
      other.density == density;

  @override
  int get hashCode => Object.hash(themeId, highContrast, fontScale, density);
}

class _Multiply extends TextScaler {
  const _Multiply(this.base, this.factor);
  final TextScaler base;
  final double factor;

  @override
  double scale(double fontSize) =>
      (base.scale(fontSize) * factor).clamp(0, fontSize * 2.0);

  @override
  double get textScaleFactor => scale(14) / 14;

  @override
  TextScaler clamp({double minScaleFactor = 0, double maxScaleFactor = 1e9}) =>
      TextScaler.linear(
        textScaleFactor.clamp(minScaleFactor, maxScaleFactor).toDouble(),
      );

  @override
  bool operator ==(Object other) =>
      other is _Multiply && other.base == base && other.factor == factor;

  @override
  int get hashCode => Object.hash(base, factor);
}

/// All user-facing strings of the screen, supplied by l10n (en and ar).
class ReevAppearanceLabels {
  const ReevAppearanceLabels({
    required this.title,
    required this.theme,
    required this.dark,
    required this.light,
    required this.highContrast,
    required this.highContrastHint,
    required this.fontSize,
    required this.fontSizeHint,
    required this.density,
    required this.compact,
    required this.comfortable,
    required this.spacious,
    required this.preview,
    required this.previewUser,
    required this.previewReply,
    required this.selected,
    required this.themeName,
  });

  final String title;
  final String theme;
  final String dark;
  final String light;
  final String highContrast;
  final String highContrastHint;
  final String fontSize;
  final String fontSizeHint;
  final String density;
  final String compact;
  final String comfortable;
  final String spacious;
  final String preview;
  final String previewUser;
  final String previewReply;
  final String selected;

  /// Localized theme name (en or ar) for a spec.
  final String Function(ReevThemeSpec) themeName;
}

/// Settings > Appearance. A scrolling column of: live preview, theme picker
/// (26 themes, dark then light, two-column cards with a real mini preview),
/// high-contrast switch strip, font-size steps, density option strips.
/// Every control is a 48 dp hit target. Nothing here uses real blur.
class ReevAppearanceScreen extends StatelessWidget {
  const ReevAppearanceScreen({
    super.key,
    required this.value,
    required this.onChanged,
    required this.labels,
    this.themes,
  });

  final ReevAppearance value;
  final ValueChanged<ReevAppearance> onChanged;
  final ReevAppearanceLabels labels;

  /// Defaults to the whole library ([ReevThemes.all]).
  final List<ReevThemeSpec>? themes;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final all = themes ?? ReevThemes.all;
    final dark = all.where((t) => t.dark).toList();
    final light = all.where((t) => !t.dark).toList();
    final gap = ReevSpacing.s4 + value.density.extraGap;
    return ListView(
      padding: const EdgeInsetsDirectional.fromSTEB(
        ReevSpacing.s3,
        ReevSpacing.s3,
        ReevSpacing.s3,
        ReevSpacing.s8,
      ),
      children: [
        Semantics(
          header: true,
          child: BidiText(
            labels.title,
            style: type.settingsTitle.copyWith(color: colors.foreground),
          ),
        ),
        SizedBox(height: gap),
        _Preview(labels: labels, value: value),
        SizedBox(height: gap),
        _Section(labels.theme),
        _ThemeGroup(
          heading: labels.dark,
          icon: Icons.dark_mode_outlined,
          specs: dark,
          value: value,
          labels: labels,
          onChanged: onChanged,
        ),
        const SizedBox(height: ReevSpacing.s3),
        _ThemeGroup(
          heading: labels.light,
          icon: Icons.light_mode_outlined,
          specs: light,
          value: value,
          labels: labels,
          onChanged: onChanged,
        ),
        SizedBox(height: gap),
        ReevPillRow(
          title: labels.highContrast,
          subtitle: labels.highContrastHint,
          leading: const Icon(Icons.contrast),
          onTap: () =>
              onChanged(value.copyWith(highContrast: !value.highContrast)),
          trailing: ReevSwitch(
            dense: true,
            value: value.highContrast,
            semanticLabel: labels.highContrast,
            onChanged: (v) => onChanged(value.copyWith(highContrast: v)),
          ),
        ),
        SizedBox(height: gap),
        _Section(labels.fontSize),
        _FontScale(value: value, labels: labels, onChanged: onChanged),
        SizedBox(height: gap),
        _Section(labels.density),
        for (final d in ReevDensity.values)
          Padding(
            padding: const EdgeInsetsDirectional.only(bottom: 2),
            child: ReevPillRow(
              title: switch (d) {
                ReevDensity.compact => labels.compact,
                ReevDensity.comfortable => labels.comfortable,
                ReevDensity.spacious => labels.spacious,
              },
              leading: Icon(switch (d) {
                ReevDensity.compact => Icons.density_small,
                ReevDensity.comfortable => Icons.density_medium,
                ReevDensity.spacious => Icons.density_large,
              }),
              selected: value.density == d,
              trailing: value.density == d
                  ? Icon(Icons.check, color: colors.brand)
                  : null,
              onTap: () => onChanged(value.copyWith(density: d)),
              semanticLabel: value.density == d
                  ? '${switch (d) {
                      ReevDensity.compact => labels.compact,
                      ReevDensity.comfortable => labels.comfortable,
                      ReevDensity.spacious => labels.spacious,
                    }}, ${labels.selected}'
                  : null,
            ),
          ),
      ],
    );
  }
}

class _Section extends StatelessWidget {
  const _Section(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.only(
      start: ReevSpacing.s2,
      bottom: ReevSpacing.s2,
    ),
    child: Semantics(
      header: true,
      child: BidiText(
        text,
        style: context.typography.sm.copyWith(
          color: context.colors.foregroundSubtle,
          fontWeight: FontWeight.w600,
        ),
      ),
    ),
  );
}

/// Live preview: a user bubble and a reply, drawn from the CURRENT theme so
/// a font-size or contrast change is visible immediately.
class _Preview extends StatelessWidget {
  const _Preview({required this.labels, required this.value});
  final ReevAppearanceLabels labels;
  final ReevAppearance value;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return ReevFakeGlass(
      borderRadius: context.shape.xlRadius,
      child: Padding(
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            BidiText(
              labels.preview,
              style: type.xs.copyWith(color: colors.foregroundSubtle),
            ),
            const SizedBox(height: ReevSpacing.s2),
            Align(
              alignment: AlignmentDirectional.centerEnd,
              child: Container(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s3,
                  vertical: ReevSpacing.s2,
                ),
                decoration: BoxDecoration(
                  color: colors.secondary,
                  borderRadius: context.shape.xlRadius,
                  border: Border.all(color: colors.border),
                ),
                child: BidiText(
                  labels.previewUser,
                  style: type.base.copyWith(color: colors.foreground),
                ),
              ),
            ),
            const SizedBox(height: ReevSpacing.s2),
            BidiText(
              labels.previewReply,
              style: type.base.copyWith(color: colors.foreground),
            ),
          ],
        ),
      ),
    );
  }
}

class _ThemeGroup extends StatelessWidget {
  const _ThemeGroup({
    required this.heading,
    required this.icon,
    required this.specs,
    required this.value,
    required this.labels,
    required this.onChanged,
  });
  final String heading;
  final IconData icon;
  final List<ReevThemeSpec> specs;
  final ReevAppearance value;
  final ReevAppearanceLabels labels;
  final ValueChanged<ReevAppearance> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(
            start: ReevSpacing.s2,
            bottom: ReevSpacing.s2,
          ),
          child: Row(
            children: [
              Icon(icon, size: 16, color: colors.foregroundSubtle),
              const SizedBox(width: ReevSpacing.s2),
              BidiText(
                '$heading (${specs.length})',
                style: context.typography.caption.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
          ),
        ),
        LayoutBuilder(
          builder: (context, box) {
            const gap = ReevSpacing.s2;
            final cols = box.maxWidth >= 560 ? 3 : 2;
            final w = (box.maxWidth - gap * (cols - 1)) / cols;
            return Wrap(
              spacing: gap,
              runSpacing: gap,
              children: [
                for (final s in specs)
                  SizedBox(
                    width: w,
                    child: ReevThemeCard(
                      spec: s,
                      name: labels.themeName(s),
                      selected: s.id == value.themeId,
                      selectedLabel: labels.selected,
                      highContrast: value.highContrast,
                      onTap: () => onChanged(value.copyWith(themeId: s.id)),
                    ),
                  ),
              ],
            );
          },
        ),
      ],
    );
  }
}

/// One theme in the picker: a mini preview painted with THAT theme's own
/// colors (page, header strip, bubble, reply lines, accent chip), its name,
/// and a check when selected (selection is never color only).
class ReevThemeCard extends StatelessWidget {
  const ReevThemeCard({
    super.key,
    required this.spec,
    required this.name,
    required this.selected,
    required this.selectedLabel,
    required this.onTap,
    this.highContrast = false,
  });

  final ReevThemeSpec spec;
  final String name;
  final bool selected;
  final String selectedLabel;
  final bool highContrast;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final ui = context.colors;
    final type = context.typography;
    final c = highContrast
        ? spec.colors.highContrast(dark: spec.dark)
        : spec.colors;
    final r = context.shape.xlRadius;
    return Semantics(
      button: true,
      selected: selected,
      label: selected ? '$name, $selectedLabel' : name,
      onTap: onTap,
      excludeSemantics: true,

      child: ReevFocusRing(
        borderRadius: r,
        child: InkWell(
          borderRadius: r,
          onTap: onTap,
          child: Container(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            padding: const EdgeInsetsDirectional.all(6),
            decoration: BoxDecoration(
              borderRadius: r,
              color: ui.card,
              border: Border.all(
                color: selected ? ui.brand : ui.border,
                width: selected ? 2 : 1,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                _MiniPreview(c: c, accent: spec.accent),
                const SizedBox(height: 6),
                Row(
                  children: [
                    Expanded(
                      child: BidiText(
                        name,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: type.sm.copyWith(
                          color: ui.foreground,
                          fontWeight: selected
                              ? FontWeight.w700
                              : FontWeight.w500,
                        ),
                      ),
                    ),
                    if (selected)
                      Icon(Icons.check_circle, size: 16, color: ui.brand),
                  ],
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _MiniPreview extends StatelessWidget {
  const _MiniPreview({required this.c, required this.accent});
  final ReevColors c;
  final Color accent;

  @override
  Widget build(BuildContext context) {
    final Color bg = c.background;
    final Color card = c.card;
    final Color fg = c.foreground;
    final Color border = c.border;
    final Color brand = c.brand;
    Widget line(double f, [Color? col]) => FractionallySizedBox(
      widthFactor: f,
      alignment: AlignmentDirectional.centerStart,
      child: Container(
        height: 4,
        decoration: BoxDecoration(
          color: col ?? fg.withValues(alpha: 0.55),
          borderRadius: BorderRadius.circular(2),
        ),
      ),
    );
    return ExcludeSemantics(
      child: Container(
        height: 62,
        padding: const EdgeInsetsDirectional.all(6),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: BorderRadius.circular(10),
          border: Border.all(color: border),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Align(
              alignment: AlignmentDirectional.centerEnd,
              child: Container(
                width: 34,
                height: 12,
                decoration: BoxDecoration(
                  color: c.secondary,
                  borderRadius: BorderRadius.circular(6),
                  border: Border.all(color: border),
                ),
              ),
            ),
            const SizedBox(height: 5),
            line(0.8),
            const SizedBox(height: 4),
            line(0.55),
            const Spacer(),
            Row(
              children: [
                Container(
                  width: 16,
                  height: 6,
                  decoration: BoxDecoration(
                    color: brand,
                    borderRadius: BorderRadius.circular(3),
                  ),
                ),
                const SizedBox(width: 4),
                Expanded(
                  child: Container(
                    height: 6,
                    decoration: BoxDecoration(
                      color: card,
                      borderRadius: BorderRadius.circular(3),
                      border: Border.all(color: border),
                    ),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _FontScale extends StatelessWidget {
  const _FontScale({
    required this.value,
    required this.labels,
    required this.onChanged,
  });
  final ReevAppearance value;
  final ReevAppearanceLabels labels;
  final ValueChanged<ReevAppearance> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return ReevFakeGlass(
      borderRadius: context.shape.xlRadius,
      child: Padding(
        padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                for (var i = 0; i < ReevAppearance.fontScaleSteps.length; i++)
                  Expanded(
                    child: _FontStep(
                      scale: ReevAppearance.fontScaleSteps[i],
                      selected:
                          (ReevAppearance.fontScaleSteps[i] - value.fontScale)
                              .abs() <
                          0.01,
                      onTap: () => onChanged(
                        value.copyWith(
                          fontScale: ReevAppearance.fontScaleSteps[i],
                        ),
                      ),
                    ),
                  ),
              ],
            ),
            const SizedBox(height: ReevSpacing.s2),
            BidiText(
              labels.fontSizeHint,
              style: type.sm.copyWith(color: colors.foregroundSubtle),
            ),
          ],
        ),
      ),
    );
  }
}

/// One font-size step: an "Aa" sample at its own size over its percentage.
/// Fixed (unscaled) so the five steps always fit one row; the selected step
/// has a filled pill and bold text, not color only.
class _FontStep extends StatelessWidget {
  const _FontStep({
    required this.scale,
    required this.selected,
    required this.onTap,
  });
  final double scale;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final pct = '${(scale * 100).round()}%';
    return Semantics(
      button: true,
      selected: selected,
      label: pct,
      onTap: onTap,
      excludeSemantics: true,

      child: MediaQuery(
        data: MediaQuery.of(context).copyWith(textScaler: TextScaler.noScaling),
        child: ReevFocusRing(
          borderRadius: context.shape.lgRadius,
          child: InkWell(
            borderRadius: context.shape.lgRadius,
            onTap: onTap,
            child: Container(
              constraints: const BoxConstraints(minHeight: 56),
              margin: const EdgeInsetsDirectional.symmetric(horizontal: 1),
              decoration: BoxDecoration(
                borderRadius: context.shape.lgRadius,
                color: selected ? colors.selected : null,
                border: selected
                    ? Border.all(color: colors.brand, width: 1.5)
                    : null,
              ),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Text(
                    'Aa',
                    style: type.base.copyWith(
                      fontSize: type.base.fontSize! * scale,
                      height: 1.1,
                      color: colors.foreground,
                      fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    pct,
                    style: type.xs.copyWith(
                      color: selected
                          ? colors.foreground
                          : colors.foregroundSubtle,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
