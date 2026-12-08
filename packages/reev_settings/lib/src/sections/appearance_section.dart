import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Appearance > Code themes, split by the side each one belongs to.
///
/// Deliberate deviation from the reference: it types both halves as shiki's
/// whole bundled set (codePreviewSettings.ts:11-12), so a reader can put a dark
/// theme in the light half. We do not, because Dracula's string colour
/// (#F1FA8C) on a white surface is close to invisible, and unreadable code is a
/// defect whatever upstream allows. Do not "fix" this back toward the
/// reference; the reason it is here is the reason it stays.
const codeLightThemeOptions = ['GitHub Light', 'Solarized Light'];
const codeDarkThemeOptions = [
  'GitHub Dark',
  'Solarized Dark',
  'One Dark Pro',
  'Dracula',
];
const codeThemeOptions = [
  ...codeLightThemeOptions,
  ...codeDarkThemeOptions,
];

/// The stored value, kept on its own side. A pref written before the split can
/// hold a dark theme in the light half, and a select whose value is not in its
/// items throws.
String coerceLightCodeTheme(String v) =>
    codeLightThemeOptions.contains(v) ? v : codeLightThemeOptions.first;
String coerceDarkCodeTheme(String v) =>
    codeDarkThemeOptions.contains(v) ? v : codeDarkThemeOptions.first;

/// Port of `AppearanceSectionContent` (settingsCodePreview.tsx).
class AppearanceSection extends StatelessWidget {
  const AppearanceSection({super.key, required this.scope});
  final SectionScope scope;

  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final c = scope.c;
    final col = context.colors;
    String modeLabel(SettingsThemeMode m) => switch (m) {
      SettingsThemeMode.system => l.settingsThemeModeSystem,
      SettingsThemeMode.dark => l.settingsThemeModeDark,
      SettingsThemeMode.zaiLight => l.settingsThemeModeZaiLight,
    };
    final modeIcon = {
      SettingsThemeMode.system: Icons.monitor,
      SettingsThemeMode.dark: Icons.dark_mode_outlined,
      SettingsThemeMode.zaiLight: Icons.light_mode_outlined,
    };
    return SectionStack(
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SettingsSubheading(
              title: l.settingsAppearanceInterfaceTitle,
              description: l.settingsAppearanceInterfaceDescription,
            ),
            const SizedBox(height: 12),
            SettingsGroupCard(
              children: [
                SettingsRow(
                  wide: true,
                  label: l.settingsThemeMode,
                  description: l.settingsThemeModeDescription,
                  control: SettingsSelect<SettingsThemeMode>(
                    semanticLabel: l.settingsThemeMode,
                    width: 200,
                    value: c.themeMode,
                    icons: modeIcon,
                    options: [
                      for (final m in const [
                        SettingsThemeMode.system,
                        SettingsThemeMode.zaiLight,
                        SettingsThemeMode.dark,
                      ])
                        (value: m, label: modeLabel(m)),
                    ],
                    onChanged: (v) => c.update((s) => s.themeMode = v),
                  ),
                ),
                SettingsRow(
                  label: l.settingsAppearanceDarkVariants,
                  description: l.settingsAppearanceDarkVariantsDescription,
                  detail: SettingsThemeGrid(scope: scope),
                ),
                SettingsRow(
                  wide: true,
                  label: l.settingsUiFontSize,
                  description: l.settingsUiFontSizeDescription,
                  control: SettingsFontSizeField(
                    value: c.uiFontSize.round(),
                    min: 12,
                    max: 18,
                    semanticLabel: l.settingsUiFontSize,
                    onChanged: (v) =>
                        c.update((s) => s.uiFontSize = v.toDouble()),
                  ),
                ),
              ],
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SettingsSubheading(
              title: l.settingsAppearanceCodeTitle,
              description: l.settingsAppearanceCodeDescription,
            ),
            const SizedBox(height: 12),
            SettingsGroupCard(
              children: [
                SettingsRow(
                  wide: true,
                  label: l.settingsLightTheme,
                  description: l.settingsLightThemeDescription,
                  control: SettingsSelect<String>(
                    value: coerceLightCodeTheme(c.lightCodeTheme),
                    options: [
                      for (final v in codeLightThemeOptions)
                        (value: v, label: v),
                    ],
                    onChanged: (v) => c.update((s) => s.lightCodeTheme = v),
                  ),
                ),
                SettingsRow(
                  wide: true,
                  label: l.settingsDarkTheme,
                  description: l.settingsDarkThemeDescription,
                  control: SettingsSelect<String>(
                    value: coerceDarkCodeTheme(c.darkCodeTheme),
                    options: [
                      for (final v in codeDarkThemeOptions)
                        (value: v, label: v),
                    ],
                    onChanged: (v) => c.update((s) => s.darkCodeTheme = v),
                  ),
                ),
                SettingsRow(
                  label: l.settingsShowLineNumbers,
                  description: l.settingsShowLineNumbersDescription,
                  control: switchControl(
                    l.settingsShowLineNumbers,
                    c.showLineNumbers,
                    (v) => c.update((s) => s.showLineNumbers = v),
                  ),
                ),
                SettingsRow(
                  label: l.settingsWrapLongLines,
                  description: l.settingsWrapLongLinesDescription,
                  control: switchControl(
                    l.settingsWrapLongLines,
                    c.wrapLongLines,
                    (v) => c.update((s) => s.wrapLongLines = v),
                  ),
                ),
                SettingsRow(
                  wide: true,
                  label: l.settingsFontSize,
                  description: l.settingsFontSizeDescription,
                  control: SettingsRangeControl(
                    value: c.codeFontSize,
                    min: kCodeFontSizeMin,
                    max: kCodeFontSizeMax,
                    divisions: (kCodeFontSizeMax - kCodeFontSizeMin).round(),
                    valueLabel: '${c.codeFontSize.round()}px',
                    onChanged: (v) => c.update((s) => s.codeFontSize = v),
                  ),
                ),
              ],
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SettingsSubheading(
              title: l.settingsPreviewSectionTitle,
              description: l.settingsPreviewDescription,
            ),
            const SizedBox(height: 12),
            LayoutBuilder(
              builder: (context, box) {
                final wide = box.maxWidth >= 640;
                final a = _ThemePreviewCard(
                  title: l.settingsPreviewLight,
                  themeName: c.lightCodeTheme,
                  light: true,
                  active: c.themeMode == SettingsThemeMode.zaiLight,
                  scope: scope,
                );
                final b = _ThemePreviewCard(
                  title: l.settingsPreviewDark,
                  themeName: c.darkCodeTheme,
                  light: false,
                  active: c.themeMode != SettingsThemeMode.zaiLight,
                  scope: scope,
                );
                return wide
                    ? Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Expanded(child: a),
                          const SizedBox(width: 16),
                          Expanded(child: b),
                        ],
                      )
                    : Column(children: [a, const SizedBox(height: 16), b]);
              },
            ),
          ],
        ),
        SizedBox(height: 0, child: ColoredBox(color: col.background)),
      ],
    );
  }
}

class _ThemePreviewCard extends StatelessWidget {
  const _ThemePreviewCard({
    required this.title,
    required this.themeName,
    required this.light,
    required this.active,
    required this.scope,
  });
  final String title, themeName;
  final bool light, active;
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    // Preview surface is fixed per mode (source pins --color-background).
    final bg = light ? const Color(0xFFF8F8F8) : const Color(0xFF161616);
    final fg = light ? const Color(0xFF0D0D0D) : const Color(0xFFFFFFFF);
    final dim = fg.withValues(alpha: 0.55);
    final lines = const [
      ('1', 'function greet(name: string) {'),
      ('2', '  return `Hello, \${name}`;'),
      ('3', '}'),
    ];
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.card,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: c.border),
      ),
      child: ClipRRect(
        borderRadius: context.shape.xlRadius,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: 16,
                vertical: 12,
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          title,
                          style: t.base.copyWith(
                            color: c.foreground,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        Text(
                          themeName,
                          style: t.base.copyWith(color: c.foregroundSubtle),
                        ),
                      ],
                    ),
                  ),
                  SettingsBadge(
                    active
                        ? scope.l.settingsPreviewBadgeActive
                        : (light
                              ? scope.l.settingsPreviewBadgeLight
                              : scope.l.settingsPreviewBadgeDark),
                  ),
                ],
              ),
            ),
            Divider(height: 1, thickness: 1, color: c.border),
            Padding(
              padding: const EdgeInsets.all(8),
              child: Container(
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: bg,
                  borderRadius: context.shape.lgRadius,
                ),
                child: Directionality(
                  textDirection: TextDirection.ltr, // code is always LTR
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      for (final (n, code) in lines)
                        Row(
                          children: [
                            if (scope.c.showLineNumbers)
                              SizedBox(
                                width: 24,
                                child: Text(
                                  n,
                                  style: t.monoBase.copyWith(
                                    color: dim,
                                    fontSize: scope.c.codeFontSize,
                                  ),
                                ),
                              ),
                            Flexible(
                              child: Text(
                                code,
                                softWrap: scope.c.wrapLongLines,
                                style: t.monoBase.copyWith(
                                  color: fg,
                                  fontSize: scope.c.codeFontSize,
                                ),
                              ),
                            ),
                          ],
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// One theme card: mini preview, name, check badge, outlined when selected.
class _ThemeCardData {
  const _ThemeCardData(
    this.id,
    this.nameEn,
    this.nameAr,
    this.bg,
    this.surface,
    this.card,
    this.border,
    this.accent,
    this.dark,
  );
  final String id, nameEn, nameAr;
  final Color bg, surface, card, border, accent;
  final bool dark;
  String name(bool ar) => ar ? nameAr : nameEn;

  factory _ThemeCardData.fromSpec(ReevThemeSpec s, {String? nameEn}) =>
      _ThemeCardData(
        s.id,
        nameEn ?? s.nameEn,
        s.nameAr,
        s.background,
        s.panel,
        s.card,
        s.foreground.withValues(alpha: s.dark ? 0.15 : 0.18),
        s.accent,
        s.dark,
      );
}

/// The design library already orders the original six dark variants first
/// (zai-dark, oled, midnight, graphite, navy, dim), then the extra themes.
List<_ThemeCardData> _darkCards() => [for (final s in ReevThemes.dark) _ThemeCardData.fromSpec(s)];

List<_ThemeCardData> _lightCards() => [for (final s in ReevThemes.light) _ThemeCardData.fromSpec(s)];

/// Grid of preview cards (2 columns on phones), Dark group then Light group.
/// Persists `darkVariant` / `lightVariant` and sets the mode to match.
class SettingsThemeGrid extends StatelessWidget {
  const SettingsThemeGrid({super.key, required this.scope});
  final SectionScope scope;

  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final c = scope.c;
    final col = context.colors;
    final t = context.typography;
    final ar = Localizations.localeOf(context).languageCode == 'ar';

    Widget grid(
      String title,
      List<_ThemeCardData> cards,
      String selected,
      void Function(_ThemeCardData) pick,
    ) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.only(top: 4, bottom: 8),
            child: Semantics(
              header: true,
              child: Text(
                title,
                style: t.sm.copyWith(
                  color: col.foregroundSubtle,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ),
          ),
          LayoutBuilder(
            builder: (context, box) {
              final cols = box.maxWidth >= 560 ? 3 : 2;
              const gap = 10.0;
              final w = (box.maxWidth - gap * (cols - 1)) / cols;
              return Wrap(
                spacing: gap,
                runSpacing: gap,
                children: [
                  for (final d in cards)
                    SizedBox(
                      width: w,
                      child: _ThemeCard(
                        data: d,
                        ar: ar,
                        selected: d.id == selected,
                        onTap: () => pick(d),
                      ),
                    ),
                ],
              );
            },
          ),
        ],
      );
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        grid(
          l.settingsThemeModeDark,
          _darkCards(),
          c.darkVariant,
          (d) => c.update((s) {
            s.darkVariant = d.id;
            s.themeMode = SettingsThemeMode.dark;
          }),
        ),
        const SizedBox(height: 8),
        grid(
          l.settingsThemeModeLight,
          _lightCards(),
          c.lightVariant,
          (d) => c.update((s) {
            s.lightVariant = d.id;
            s.themeMode = SettingsThemeMode.zaiLight;
          }),
        ),
      ],
    );
  }
}

class _ThemeCard extends StatelessWidget {
  const _ThemeCard({
    required this.data,
    required this.ar,
    required this.selected,
    required this.onTap,
  });
  final _ThemeCardData data;
  final bool ar, selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final col = context.colors;
    final t = context.typography;
    final d = data;
    final r = BorderRadius.circular(10);
    Widget bar(double w, Color k, double a) => Container(
      width: w,
      height: 4,
      decoration: BoxDecoration(
        color: k.withValues(alpha: a),
        borderRadius: BorderRadius.circular(2),
      ),
    );
    final neutral = d.dark ? const Color(0xFFD4D4D4) : const Color(0xFF404040);
    final preview = Directionality(
      textDirection: TextDirection.ltr,
      child: ExcludeSemantics(
        child: Container(
          height: 64,
          decoration: BoxDecoration(
            color: d.bg,
            borderRadius: BorderRadius.circular(6),
            border: Border.all(color: d.border),
          ),
          clipBehavior: Clip.antiAlias,
          child: Column(
            children: [
              Container(
                height: 16,
                padding: const EdgeInsets.symmetric(horizontal: 6),
                decoration: BoxDecoration(
                  color: d.surface,
                  border: Border(bottom: BorderSide(color: d.border)),
                ),
                child: Row(
                  children: [
                    Container(
                      width: 6,
                      height: 6,
                      decoration: BoxDecoration(
                        color: d.accent,
                        shape: BoxShape.circle,
                      ),
                    ),
                    const SizedBox(width: 4),
                    bar(24, d.accent, 0.4),
                    const Spacer(),
                    bar(12, neutral, 0.4),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.all(6),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Container(
                      padding: const EdgeInsets.all(4),
                      decoration: BoxDecoration(
                        color: d.card,
                        borderRadius: BorderRadius.circular(4),
                        border: Border.all(color: d.border),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          bar(40, neutral, 0.7),
                          const SizedBox(height: 2),
                          bar(24, neutral, 0.3),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
    return Semantics(
      button: true,
      selected: selected,
      label: d.name(ar),
      excludeSemantics: true,
      child: InkWell(
        borderRadius: r,
        onTap: onTap,
        child: Container(
          constraints: const BoxConstraints(minHeight: 48),
          padding: const EdgeInsets.all(8),
          decoration: BoxDecoration(
            color: col.card,
            borderRadius: r,
            border: Border.all(
              color: selected ? col.primary : col.border,
              width: selected ? 2 : 1,
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              preview,
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: Text(
                      d.name(ar),
                      style: t.sm.copyWith(
                        color: col.foreground,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                  if (selected)
                    Container(
                      width: 16,
                      height: 16,
                      decoration: BoxDecoration(
                        color: col.primary,
                        shape: BoxShape.circle,
                      ),
                      child: Icon(
                        Icons.check,
                        size: 11,
                        color: col.primaryForeground,
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Numeric field with a `px` suffix; commits (clamped, rounded) on blur or submit.
class SettingsFontSizeField extends StatefulWidget {
  const SettingsFontSizeField({
    super.key,
    required this.value,
    required this.min,
    required this.max,
    required this.onChanged,
    this.semanticLabel,
  });
  final int value, min, max;
  final ValueChanged<int> onChanged;
  final String? semanticLabel;
  @override
  State<SettingsFontSizeField> createState() => _SettingsFontSizeFieldState();
}

class _SettingsFontSizeFieldState extends State<SettingsFontSizeField> {
  late final _c = TextEditingController(text: '${widget.value}');
  void _commit() {
    final parsed = int.tryParse(_c.text.trim());
    final next = parsed == null
        ? widget.value
        : parsed.clamp(widget.min, widget.max);
    _c.text = '$next';
    if (next != widget.value) widget.onChanged(next);
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final col = context.colors;
    return Semantics(
      label: widget.semanticLabel,
      textField: true,
      child: SizedBox(
        width: 112,
        child: Focus(
          onFocusChange: (f) {
            if (!f) _commit();
          },
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Stack(
              alignment: Alignment.centerRight,
              children: [
                ReevTextField(
                  controller: _c,
                  hint: '${widget.min}-${widget.max}',
                  onChanged: (_) {},
                  mobileInputSafe: false,
                ),
                Padding(
                  padding: const EdgeInsets.only(right: 10),
                  child: IgnorePointer(
                    child: Text(
                      'px',
                      style: context.typography.base.copyWith(
                        color: col.foregroundSubtle,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
