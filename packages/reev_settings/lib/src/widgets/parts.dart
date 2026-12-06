import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';

/// Content column of every settings screen: `mx-auto max-w-4xl px-4 lg:px-8`.
const double settingsContentMaxWidth = 896;

/// Port of `SettingsGroupCard`: bordered card, rows separated by hairlines.
class SettingsGroupCard extends StatelessWidget {
  const SettingsGroupCard({super.key, required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final r = BorderRadius.circular(12);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.card,
        borderRadius: r,
        border: Border.all(color: c.border),
      ),
      child: ClipRRect(
        borderRadius: r,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (var i = 0; i < children.length; i++) ...[
              if (i > 0) Divider(height: 1, thickness: 1, color: c.border),
              children[i],
            ],
          ],
        ),
      ),
    );
  }
}

/// Gap between option strips (same visual rhythm as the old divider list).
const double settingsStripGap = 4;

/// One option as its own fully rounded strip (iOS style): no divider lines.
class SettingsPillStrip extends StatelessWidget {
  const SettingsPillStrip({super.key, required this.child, this.fill});
  final Widget child;
  final Color? fill;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final r = BorderRadius.circular(12);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: fill ?? c.card,
        borderRadius: r,
        border: Border.all(color: c.border.withValues(alpha: 0.6)),
      ),
      child: ClipRRect(borderRadius: r, child: child),
    );
  }
}

/// Port of `SettingsRow`. Two columns from 640dp, stacked below it.
class SettingsRow extends StatelessWidget {
  const SettingsRow({
    super.key,
    required this.label,
    this.description,
    this.control,
    this.detail,
    this.wide = false,
  });
  final String label;
  final String? description;
  final Widget? control;
  final Widget? detail;
  final bool wide;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final text = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          label,
          style: t.base.copyWith(
            color: c.foreground,
            fontWeight: FontWeight.w500,
          ),
        ),
        if (description != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: 4),
            child: Text(
              description!,
              style: t.sm.copyWith(color: c.foregroundSubtle, height: 1.4),
            ),
          ),
      ],
    );
    return Padding(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 18,
        vertical: 10,
      ),
      child: LayoutBuilder(
        builder: (context, box) {
          final twoCol = box.maxWidth >= 600;
          final controlWidth = wide ? 280.0 : 192.0;
          if (!twoCol &&
              detail == null &&
              control != null &&
              (description?.length ?? 0) <= 90) {
            // Compact control (switch / select): label and control share one line.
            return Row(
              children: [
                Expanded(child: text),
                const SizedBox(width: 12),
                ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: box.maxWidth * (wide ? 0.48 : 0.44),
                  ),
                  child: control!,
                ),
              ],
            );
          }
          if (!twoCol) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                text,
                if (control != null || (wide && detail != null)) ...[
                  const SizedBox(height: 8),
                  Align(
                    alignment: AlignmentDirectional.centerEnd,
                    child: Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [if (wide && detail != null) detail!, ?control],
                    ),
                  ),
                ],
                if (!wide && detail != null) ...[
                  const SizedBox(height: 12),
                  detail!,
                ],
              ],
            );
          }
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: [
                  Expanded(child: text),
                  const SizedBox(width: 16),
                  SizedBox(
                    width: controlWidth,
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.end,
                      children: [
                        if (wide && detail != null) detail!,
                        if (control != null) Flexible(child: control!),
                      ],
                    ),
                  ),
                ],
              ),
              if (!wide && detail != null) ...[
                const SizedBox(height: 12),
                detail!,
              ],
            ],
          );
        },
      ),
    );
  }
}

/// Section title block used inside a section (e.g. appearance "Interface Setting").
class SettingsSubheading extends StatelessWidget {
  const SettingsSubheading({super.key, required this.title, this.description});
  final String title;
  final String? description;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: Text(
            title,
            style: t.lg.copyWith(
              color: c.foreground,
              fontWeight: FontWeight.w600,
            ),
          ),
        ),
        if (description != null)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: 4),
            child: Text(
              description!,
              style: t.base.copyWith(color: c.foregroundSubtle, height: 1.5),
            ),
          ),
      ],
    );
  }
}

class SettingsBadge extends StatelessWidget {
  const SettingsBadge(this.label, {super.key});
  final String label;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: context.shape.mdRadius,
      ),
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 10,
          vertical: 4,
        ),
        child: Text(
          label,
          style: context.typography.base.copyWith(
            color: c.foregroundSubtle,
            fontWeight: FontWeight.w500,
          ),
        ),
      ),
    );
  }
}

/// Bordered small pill (title badge e.g. "Beta").
class SettingsTitleBadge extends StatelessWidget {
  const SettingsTitleBadge(this.label, {super.key});
  final String label;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Container(
      constraints: const BoxConstraints(minHeight: 24), // grows with text scale (was fixed 24)
      padding: const EdgeInsetsDirectional.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        borderRadius: context.shape.mdRadius,
        border: Border.all(color: c.border),
      ),
      child: Text(
        label,
        style: context.typography.xs.copyWith(
          color: c.foreground,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }
}

enum SettingsScope { defaultScope, user, workspace }

class SettingsScopeBadge extends StatelessWidget {
  const SettingsScopeBadge({
    super.key,
    required this.scope,
    required this.label,
  });
  final SettingsScope scope;
  final String label;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final icon = switch (scope) {
      SettingsScope.workspace => Icons.folder_outlined,
      SettingsScope.user => Icons.person_outline,
      SettingsScope.defaultScope => Icons.circle_outlined,
    };
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 8,
        vertical: 2,
      ),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: c.border),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(icon, size: 14, color: c.foregroundSubtle),
          const SizedBox(width: 4),
          Flexible(
            child: Text(
              label,
              overflow: TextOverflow.ellipsis,
              style: context.typography.sm.copyWith(color: c.foreground),
            ),
          ),
        ],
      ),
    );
  }
}

enum SettingsTone { green, amber, red, muted, subtle }

/// Port of `StatusDot` (never color-only: pair with a text label at call site).
class SettingsStatusDot extends StatelessWidget {
  const SettingsStatusDot({super.key, required this.tone});
  final SettingsTone tone;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final color = switch (tone) {
      SettingsTone.green => c.success,
      SettingsTone.amber => c.warning,
      SettingsTone.red => c.destructive,
      SettingsTone.muted => c.foregroundSubtle,
      SettingsTone.subtle => c.foregroundSubtlest,
    };
    return Container(
      width: 8,
      height: 8,
      decoration: BoxDecoration(color: color, shape: BoxShape.circle),
    );
  }
}

/// Port of the Select trigger: bordered field + chevron, opens a menu.
class SettingsSelect<T> extends StatelessWidget {
  const SettingsSelect({
    super.key,
    required this.value,
    required this.options,
    required this.onChanged,
    this.width,
    this.semanticLabel,
    this.icons,
  });
  final Map<T, IconData>? icons;
  final T value;
  final List<({T value, String label})> options;
  final ValueChanged<T>? onChanged;
  final double? width;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final current = options.firstWhere(
      (o) => o.value == value,
      orElse: () => options.first,
    );
    final field = Container(
      constraints: const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
      padding: const EdgeInsetsDirectional.only(start: 12, end: 8),
      decoration: BoxDecoration(
        color: c.input,
        borderRadius: context.shape.lgRadius,
        border: Border.all(color: c.inputBorder),
      ),
      child: Row(
        children: [
          if (icons?[current.value] != null) ...[
            Icon(icons![current.value], size: 16, color: c.foreground),
            const SizedBox(width: 8),
          ],
          Expanded(
            child: Text(
              current.label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.typography.base.copyWith(color: c.foreground),
            ),
          ),
          Icon(Icons.expand_more, size: 18, color: c.foregroundSubtle),
        ],
      ),
    );
    return Semantics(
      label: semanticLabel,
      value: current.label,
      button: true,
      child: SizedBox(
        width: width,
        child: ReevMenu<T>(
          items: [
            for (final o in options)
              ReevMenuItem(
                value: o.value,
                label: o.label,
                icon: icons?[o.value],
              ),
          ],
          onSelected: (v) => onChanged?.call(v),
          child: field,
        ),
      ),
    );
  }
}

/// Port of `SettingsRangeControl` (slider + value label).
class SettingsRangeControl extends StatelessWidget {
  const SettingsRangeControl({
    super.key,
    required this.value,
    required this.min,
    required this.max,
    required this.divisions,
    required this.onChanged,
    required this.valueLabel,
    this.semanticLabel,
  });
  final double value, min, max;
  final int divisions;
  final ValueChanged<double> onChanged;
  final String valueLabel;
  final String? semanticLabel;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 280),
      child: Row(
        children: [
          Expanded(
            child: SliderTheme(
              data: SliderTheme.of(context).copyWith(
                activeTrackColor: c.primary,
                inactiveTrackColor: c.secondary,
                thumbColor: c.primary,
                trackHeight: 6,
              ),
              child: Slider(
                value: value,
                min: min,
                max: max,
                divisions: divisions,
                semanticFormatterCallback: (_) => valueLabel,
                label: valueLabel,
                onChanged: onChanged,
              ),
            ),
          ),
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 40),
            child: Text(
              valueLabel,
              textAlign: TextAlign.end,
              style: context.typography.base.copyWith(
                color: c.foreground,
                fontWeight: FontWeight.w500,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Port of `SettingsSegmentedTabs` / `SegmentPill`: pill track, scrollable.
class SettingsSegmentedTabs<T> extends StatelessWidget {
  const SettingsSegmentedTabs({
    super.key,
    required this.items,
    required this.value,
    required this.onChanged,
  });
  final List<({T value, String label})> items;
  final T value;
  final ValueChanged<T> onChanged;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final style = context.typography.base.copyWith(fontWeight: FontWeight.w500);
    final chips = [
      for (final i in items)
        Semantics(
          button: true,
          selected: i.value == value,
          child: InkWell(
            borderRadius: BorderRadius.circular(999),
            onTap: () => onChanged(i.value),
            child: IntrinsicWidth(
              // In the Wrap branch children get a bounded line width and
              // the chip's Align would expand to fill it, stretching every
              // chip across the line. IntrinsicWidth pins the chip to its
              // text-plus-padding width there; in the scroll-row branch the
              // width is already unbounded, so this is pixel-identical.
              child: Container(
                height: 32,
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: 12,
                ),
                alignment: AlignmentDirectional.center,
                decoration: BoxDecoration(
                  color: i.value == value ? c.selected : null,
                  borderRadius: BorderRadius.circular(999),
                ),
                child: Text(
                  i.label,
                  style: style.copyWith(
                    color: i.value == value
                        ? c.foreground
                        : c.foregroundSubtle,
                  ),
                ),
              ),
            ),
          ),
        ),
    ];
    return LayoutBuilder(
      builder: (context, bc) {
        // Measure the chips exactly as the chip Containers lay them out:
        // label width at this style and text scale, plus 12px padding per
        // side, plus the 2px track padding per side. When the set fits, the
        // track is the old fixed-height scroll row, pixel for pixel; when it
        // would overflow, the chips wrap instead of clipping the trailing
        // chip mid-glyph.
        final dir = Directionality.of(context);
        final scaler = MediaQuery.textScalerOf(context);
        var needed = 4.0;
        for (final i in items) {
          final tp = TextPainter(
            text: TextSpan(text: i.label, style: style),
            textDirection: dir,
            textScaler: scaler,
            maxLines: 1,
          )..layout();
          needed += tp.width + 24;
          tp.dispose();
        }
        final fits = needed <= bc.maxWidth;
        return Container(
          height: fits ? 36 : null,
          padding: const EdgeInsets.all(2),
          decoration: BoxDecoration(
            color: c.surface,
            borderRadius: BorderRadius.circular(999),
          ),
          child: fits
              ? SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: chips,
                  ),
                )
              : Wrap(children: chips),
        );
      },
    );
  }
}

/// Port of `SettingsSearchInput`: search icon, clear button.
class SettingsSearchField extends StatelessWidget {
  const SettingsSearchField({
    super.key,
    required this.controller,
    required this.hint,
    required this.clearLabel,
    this.onChanged,
  });
  final TextEditingController controller;
  final String hint;
  final String clearLabel;
  final ValueChanged<String>? onChanged;

  /// Reference geometry (the settings list search): h-9, rounded-xl, the search
  /// icon at left-3 size-4, and a ghost icon-sm rounded-full clear control
  /// inset at right-1, with pr-9 on the text when the clear control is showing.
  /// The height is a minimum, not a fixed 36, so a large text scale grows the
  /// field instead of clipping the hint.
  static const double _height = 36;
  static const double _iconBox = 32;
  static const double _inset = 12;
  static const double _endInset = 4;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final clearable = controller.text.isNotEmpty;
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) => ConstrainedBox(
        constraints: const BoxConstraints(minHeight: _height),
        child: TextField(
          controller: controller,
          onChanged: onChanged,
          style: context.typography.mobileInputSafe.copyWith(color: c.foreground),
          decoration: InputDecoration(
            hintText: hint,
            hintStyle: context.typography.base.copyWith(color: c.foregroundSubtle),
            filled: true,
            fillColor: c.input,
            isDense: true,
            prefixIcon: Padding(
              padding: const EdgeInsetsDirectional.only(start: _inset),
              child: Icon(Icons.search, size: 16, color: c.foregroundSubtle),
            ),
            prefixIconConstraints: const BoxConstraints(
              minWidth: _inset + _iconBox,
              minHeight: _height,
            ),
            suffixIcon: clearable
                ? Padding(
                    padding: const EdgeInsetsDirectional.only(end: _endInset),
                    child: IconButton(
                      tooltip: clearLabel,
                      icon: Icon(Icons.close, size: 14, color: c.foregroundSubtle),
                      visualDensity: VisualDensity.compact,
                      padding: EdgeInsets.zero,
                      constraints: const BoxConstraints.tightFor(
                          width: 28, height: 28),
                      style: IconButton.styleFrom(
                        shape: const CircleBorder(),
                        backgroundColor: Colors.transparent,
                        minimumSize: const Size(28, 28),
                      ),
                      onPressed: () {
                        controller.clear();
                        onChanged?.call('');
                      },
                    ),
                  )
                : null,
            suffixIconConstraints: const BoxConstraints(
              minWidth: _endInset + 28,
              minHeight: _height,
            ),
            contentPadding: EdgeInsetsDirectional.only(
              top: 10,
              bottom: 10,
              end: clearable ? _iconBox : 0,
            ),
            enabledBorder: OutlineInputBorder(
              borderRadius: context.shape.xlRadius,
              borderSide: BorderSide(color: c.inputBorder),
            ),
            focusedBorder: OutlineInputBorder(
              borderRadius: context.shape.xlRadius,
              borderSide: BorderSide(color: c.inputBorderFocused, width: 2),
            ),
          ),
        ),
      ),
    );
  }
}

/// Port of `SettingsResourceHeaderActions`: [more] menu, refresh, New.
class SettingsResourceHeaderActions extends StatelessWidget {
  const SettingsResourceHeaderActions({
    super.key,
    this.onRefresh,
    this.onImport,
    this.onExport,
    this.onNew,
    this.refreshing = false,
    this.newLabel,
    this.refreshLabel,
  });
  final VoidCallback? onRefresh, onImport, onExport, onNew;
  final bool refreshing;
  final String? newLabel, refreshLabel;

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        if (onImport != null || onExport != null)
          ReevMenu<String>(
            tooltip: l.settingsResourceActionsMore,
            icon: Icons.more_horiz,
            items: [
              if (onImport != null)
                ReevMenuItem(
                  value: 'import',
                  label: l.settingsResourceActionsImport,
                  icon: Icons.login,
                ),
              if (onExport != null)
                ReevMenuItem(
                  value: 'export',
                  label: l.settingsResourceActionsExport,
                  icon: Icons.download_outlined,
                ),
            ],
            onSelected: (v) =>
                v == 'import' ? onImport?.call() : onExport?.call(),
          ),
        if (onRefresh != null)
          SettingsPillButton(
            label: refreshLabel ?? l.commonRefresh,
            icon: Icons.refresh,
            onPressed: refreshing ? null : onRefresh,
          ),
        if (onNew != null)
          SettingsPillButton(
            label: newLabel ?? l.settingsCreateAction,
            icon: Icons.add,
            primary: true,
            onPressed: onNew,
          ),
      ],
    );
  }
}

/// Port of `SettingsResourceGroupHeader` + `SettingsResourceList`.
class SettingsResourceGroup extends StatelessWidget {
  const SettingsResourceGroup({
    super.key,
    required this.title,
    required this.count,
    required this.children,
    this.hint,
  });
  final String title;
  final int count;
  final String? hint;
  final List<Widget> children;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final l = ReevL10n.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.symmetric(horizontal: 4),
          child: Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.end,
            spacing: 12,
            runSpacing: 4,
            children: [
              Row(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.baseline,
                textBaseline: TextBaseline.alphabetic,
                children: [
                  Flexible(
                    child: Text(
                      title,
                      overflow: TextOverflow.ellipsis,
                      style: t.base.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Text(
                    l.settingsResourceGroupItem(count),
                    style: t.base.copyWith(color: c.foregroundSubtlest),
                  ),
                ],
              ),
              if (hint != null)
                Text(hint!, style: t.base.copyWith(color: c.foregroundSubtle)),
            ],
          ),
        ),
        const SizedBox(height: 8),
        if (children.isNotEmpty)
          ClipRRect(
            borderRadius: BorderRadius.circular(12),
            child: ColoredBox(
              color: c.surface,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (var i = 0; i < children.length; i++) ...[
                    if (i > 0)
                      Divider(height: 1, thickness: 1, color: c.border),
                    children[i],
                  ],
                ],
              ),
            ),
          ),
      ],
    );
  }
}

/// One row inside a [SettingsResourceGroup] (server/skill/command/hook/plugin).
class SettingsResourceRow extends StatelessWidget {
  const SettingsResourceRow({
    super.key,
    required this.title,
    this.subtitle,
    this.leading,
    this.trailing,
    this.badges = const [],
    this.onTap,
  });
  final String title;
  final String? subtitle;
  final Widget? leading;
  final Widget? trailing;
  final List<Widget> badges;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return InkWell(
      onTap: onTap,
      child: ConstrainedBox(
        constraints: const BoxConstraints(
          minHeight: ReevSpacing.minTouchTarget,
        ),
        child: Padding(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: 14,
            vertical: 6,
          ),
          child: Row(
            children: [
              if (leading != null) ...[leading!, const SizedBox(width: 10)],
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Wrap(
                      spacing: 6,
                      runSpacing: 2,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        Text(
                          title,
                          textDirection: settingsTextDirection(title, context),
                          style: t.base.copyWith(
                            color: c.foreground,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                        ...badges,
                      ],
                    ),
                    if (subtitle != null)
                      Padding(
                        padding: const EdgeInsetsDirectional.only(top: 1),
                        child: Text(
                          subtitle!,
                          maxLines: 3,
                          overflow: TextOverflow.ellipsis,
                          textDirection: settingsTextDirection(
                            subtitle!,
                            context,
                          ),
                          style: t.sm.copyWith(color: c.foregroundSubtle),
                        ),
                      ),
                  ],
                ),
              ),
              if (trailing != null) ...[
                const SizedBox(width: 12),
                Builder(
                  builder: (context) => ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: MediaQuery.sizeOf(context).width * 0.45,
                    ),
                    child: Align(
                      alignment: AlignmentDirectional.centerEnd,
                      widthFactor: 1,
                      child: trailing!,
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Port of the "No X installed" empty state inside resource sections.
class SettingsEmpty extends StatelessWidget {
  const SettingsEmpty({
    super.key,
    required this.icon,
    required this.title,
    this.body,
    this.action,
  });
  final IconData icon;
  final String title;
  final String? body;
  final Widget? action;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.symmetric(vertical: 32),
    child: ReevEmptyState(icon: icon, title: title, body: body, action: action),
  );
}

/// Port of the dashed "Onboard" button style / small outlined action.
class SettingsTextField extends StatelessWidget {
  const SettingsTextField({
    super.key,
    required this.controller,
    this.hint,
    this.onChanged,
    this.mono = false,
  });
  final TextEditingController controller;
  final String? hint;
  final ValueChanged<String>? onChanged;
  final bool mono;
  @override
  Widget build(BuildContext context) => ReevTextField(
    controller: controller,
    hint: hint,
    onChanged: onChanged,
    mobileInputSafe: false,
  );
}

/// Status pill whose label can shrink (design ReevBadge does not ellipsize).
class SettingsStatusBadge extends StatelessWidget {
  const SettingsStatusBadge({
    super.key,
    required this.label,
    required this.tone,
  });
  final String label;
  final SettingsTone tone;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final (bg, fg) = switch (tone) {
      SettingsTone.green => (c.successSurface, c.successSurfaceForeground),
      SettingsTone.amber => (c.warningSurface, c.warningSurfaceForeground),
      SettingsTone.red => (
        c.destructiveSurface,
        c.destructiveSurfaceForeground,
      ),
      _ => (c.surface, c.foregroundSubtle),
    };
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 8,
        vertical: 2,
      ),
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(6),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          SettingsStatusDot(tone: tone),
          const SizedBox(width: 6),
          Flexible(
            child: Text(
              label,
              overflow: TextOverflow.ellipsis,
              style: context.typography.sm.copyWith(color: fg),
            ),
          ),
        ],
      ),
    );
  }
}

/// Switch whose accessible name is semantics-only (the row title is the visible label).
class SettingsSwitch extends StatelessWidget {
  const SettingsSwitch({
    super.key,
    required this.label,
    required this.value,
    required this.onChanged,
  });
  final String label;
  final bool value;
  final ValueChanged<bool>? onChanged;
  @override
  Widget build(BuildContext context) => ReevSwitch(
    dense: true,
    value: value,
    onChanged: onChanged,
    semanticLabel: label,
  );
}

/// Keeps "v1.0.0" together as one LTR run inside translated (RTL) text.
String settingsIsolateVersion(String s) => s.replaceAllMapped(
  RegExp('v\u2068?([^\u2069]*)\u2069?\$'),
  (m) => '\u2066v${m[1]}\u2069',
);

/// Paragraph direction follows the string (first strong letter), like the
/// original's `isRtlText`: Latin data text in an RTL UI gets an LTR paragraph.
TextDirection settingsTextDirection(String text, BuildContext context) {
  for (final r in text.runes) {
    if ((r >= 0x0590 && r <= 0x08FF) || (r >= 0xFB1D && r <= 0xFEFC))
      return TextDirection.rtl;
    if ((r >= 0x41 && r <= 0x5A) ||
        (r >= 0x61 && r <= 0x7A) ||
        (r >= 0xC0 && r <= 0x24F))
      return TextDirection.ltr;
  }
  return Directionality.of(context);
}

/// Compact rounded action button: 32dp visual height inside a 44dp hit area.
class SettingsPillButton extends StatelessWidget {
  const SettingsPillButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.primary = false,
    this.destructive = false,
    this.icon,
  });
  final String label;
  final VoidCallback? onPressed;
  final bool primary;

  /// Destructive outline style (reference form-footer delete).
  final bool destructive;
  final IconData? icon;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final fg = destructive
        ? c.destructive
        : primary
            ? c.primaryForeground
            : c.foreground;
    return Semantics(
      button: true,
      label: label,
      onTap: onPressed,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onPressed,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Center(
            widthFactor: 1,
            child: Container(
              height: 32,
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 14),
              decoration: BoxDecoration(
                color: primary ? c.primary : c.surface,
                borderRadius: BorderRadius.circular(10),
                border: primary ? null : Border.all(color: c.border),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (icon != null) ...[
                    Icon(icon, size: 15, color: fg),
                    const SizedBox(width: 6),
                  ],
                  Text(
                    label,
                    maxLines: 1,
                    style: t.sm.copyWith(
                      color: fg,
                      fontWeight: FontWeight.w500,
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

/// Integer stepper: two 48dp icon buttons around a mono value.
class SettingsCountStepper extends StatelessWidget {
  const SettingsCountStepper({
    super.key,
    required this.value,
    required this.min,
    required this.max,
    required this.label,
    required this.decreaseLabel,
    required this.increaseLabel,
    required this.onChanged,
  });
  final int value, min, max;
  final String label, decreaseLabel, increaseLabel;
  final ValueChanged<int> onChanged;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    const box = BoxConstraints(minWidth: 48, minHeight: 48);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          IconButton(
            tooltip: decreaseLabel,
            constraints: box,
            icon: const Icon(Icons.remove),
            onPressed: value <= min ? null : () => onChanged(value - 1),
          ),
          ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 32),
            child: Semantics(
              label: label,
              value: '$value',
              liveRegion: true,
              excludeSemantics: true,
              child: Text(
                '$value',
                textAlign: TextAlign.center,
                style: t.monoBase.copyWith(
                  color: c.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ),
          IconButton(
            tooltip: increaseLabel,
            constraints: box,
            icon: const Icon(Icons.add),
            onPressed: value >= max ? null : () => onChanged(value + 1),
          ),
        ],
      ),
    );
  }
}

/// House pattern for hub-backed list load states: connecting / loading /
/// error + retry, so a list never renders a failed or in-flight fetch as a
/// misleading empty list.
///
/// Connecting and loading render identically on purpose: both mean "no
/// answer yet" and neither carries more information than that. The retry
/// hook is attached in EVERY phase by loadStateOf, so the error Retry
/// always works when the state was mapped through it.
///
/// [hasStaleContent] picks the mode. The default (false) is for lists that
/// start empty: loading replaces the list area, error replaces it with the
/// message + Retry. Set it true when the caller keeps rendering its last
/// good rows underneath (loadStateOf reports loading during a background
/// refresh and error after a failed one, even with the rows still
/// attached): connecting/loading then renders only a quiet progress line
/// and error renders a compact banner, both meant to sit over the rows.
class SettingsLoadStateBody extends StatelessWidget {
  const SettingsLoadStateBody({
    super.key,
    required this.load,
    this.hasStaleContent = false,
  });
  final LoadState load;

  /// True when the caller renders its last good rows underneath: loading
  /// becomes a quiet line and error a banner instead of replacing the list.
  final bool hasStaleContent;
  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    if (load.phase == LoadPhase.error) {
      final row = Row(
        children: [
          Expanded(
            child: Text(
              load.error ?? '',
              style: t.sm.copyWith(color: c.destructive),
            ),
          ),
          const SizedBox(width: 12),
          SettingsPillButton(
            label: l.commonRetry,
            onPressed: load.retry == null ? null : () => load.retry!(),
          ),
        ],
      );
      if (!hasStaleContent) {
        return Padding(
          padding: const EdgeInsetsDirectional.symmetric(vertical: 16),
          child: row,
        );
      }
      return Container(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 12,
          vertical: 8,
        ),
        decoration: BoxDecoration(
          color: c.card,
          borderRadius: context.shape.mdRadius,
          border: Border.all(color: c.border),
        ),
        child: row,
      );
    }
    if (hasStaleContent) {
      // Quiet indicator over live rows: a thin line, no layout shift.
      return const SizedBox(
        height: 2,
        child: LinearProgressIndicator(backgroundColor: Color(0x00000000)),
      );
    }
    return Padding(
      padding: const EdgeInsetsDirectional.symmetric(vertical: 16),
      child: Center(
        child: Text(
          l.commonLoading,
          style: t.sm.copyWith(color: c.foregroundSubtle),
        ),
      ),
    );
  }
}
