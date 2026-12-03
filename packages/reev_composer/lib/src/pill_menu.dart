import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Provider / model menu: current label + chevron trigger; the popup lists
/// options as ReevPillRow strips (one glass pill per option, no dividers,
/// selected = outline + check). No blur: the pills use FakeGlass.
class ComposerPillMenu<T> extends StatelessWidget {
  const ComposerPillMenu({
    super.key,
    required this.options,
    required this.selected,
    required this.onSelected,
    required this.semanticLabel,
    this.triggerLabel,
    this.triggerSuffix,
    this.labelStyle,
    this.suffixStyle,
    this.chevronSize = 18,
    this.collapsed = false,
    this.collapsedColor,
  });
  /// Focused home composer: the trigger shrinks to a cube icon plus a green
  /// bar (old app). Still opens the same menu.
  final bool collapsed;
  final Color? collapsedColor;
  /// Dimmer text after the label (the model switcher's thought level, "On").
  final String? triggerSuffix;
  final TextStyle? labelStyle;
  final TextStyle? suffixStyle;
  final double chevronSize;
  final String? triggerLabel;
  final List<ReevOption<T>> options;
  final T selected;
  final ValueChanged<T> onSelected;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final current = options.firstWhere((o) => o.value == selected, orElse: () => options.first);
    return PopupMenuButton<T>(
      tooltip: semanticLabel,
      onSelected: onSelected,
      color: const Color(0x00000000),
      elevation: 0,
      padding: EdgeInsets.zero,
      constraints: const BoxConstraints(minWidth: 200, maxWidth: 320),
      itemBuilder: (_) => [_PillEntry<T>(options: options, selected: selected)],
      child: Semantics(
        button: true,
        label: '$semanticLabel: ${triggerLabel ?? current.label}',
        excludeSemantics: true,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: ReevPill.hitHeight, minWidth: ReevPill.hitHeight),
          child: Padding(
            padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s2),
            child: collapsed
                ? Row(mainAxisSize: MainAxisSize.min, children: [
                    Icon(Icons.view_in_ar_outlined,
                        size: 16,
                        color: collapsedColor ?? colors.foregroundSubtle),
                    const SizedBox(width: 6),
                    Container(
                      width: 2.8,
                      height: 14.1,
                      decoration: BoxDecoration(
                        color: const Color(0xFF4ABB71),
                        borderRadius: BorderRadius.circular(1.4),
                      ),
                    ),
                  ])
                : Row(mainAxisSize: MainAxisSize.min, children: [
              Flexible(
                child: Text(triggerLabel ?? current.label,
                    overflow: TextOverflow.ellipsis,
                    style: labelStyle ?? type.base.copyWith(color: colors.foregroundSubtle, fontWeight: FontWeight.w500)),
              ),
              if (triggerSuffix != null) ...[
                const SizedBox(width: 5),
                Text(triggerSuffix!, maxLines: 1, style: suffixStyle ?? labelStyle),
              ],
              Icon(Icons.expand_more, size: chevronSize, color: colors.foregroundSubtle),
            ]),
          ),
        ),
      ),
    );
  }
}

class _PillEntry<T> extends PopupMenuEntry<T> {
  const _PillEntry({required this.options, required this.selected});
  final List<ReevOption<T>> options;
  final T selected;
  @override
  double get height => options.length * ReevPill.hitHeight;
  @override
  bool represents(T? value) => false;
  @override
  State<_PillEntry<T>> createState() => _PillEntryState<T>();
}

class _PillEntryState<T> extends State<_PillEntry<T>> {
  @override
  Widget build(BuildContext context) {
    return ReevPillList(children: [
      for (final o in widget.options)
        ReevPillRow(
          title: o.label,
          subtitle: o.subtitle,
          selected: o.value == widget.selected,
          trailing: o.value == widget.selected ? const Icon(Icons.check) : null,
          onTap: () => Navigator.pop<T>(context, o.value),
        ),
    ]);
  }
}
