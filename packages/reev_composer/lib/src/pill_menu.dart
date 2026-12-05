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
    this.menuKey,
    this.onOpened,
  });

  /// Lets the host open this menu from elsewhere (the model-config banner's
  /// action opens the model menu, so the level rows are one tap away).
  final GlobalKey<PopupMenuButtonState<T>>? menuKey;

  /// Fired when the menu opens: the host refreshes its model catalog there, so
  /// a level saved in the model editor shows up without an app restart.
  final VoidCallback? onOpened;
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
      key: menuKey,
      tooltip: semanticLabel,
      onOpened: onOpened,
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
                    CustomPaint(
                        size: const Size.square(16),
                        painter: _CubePainter(collapsedColor ?? colors.foregroundSubtle)),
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
              // One Text.rich (label + dimmer suffix): a long label ellipsizes
              // first and the suffix stays attached, instead of two flex
              // siblings splitting the width and both collapsing.
              Flexible(
                child: Text.rich(
                  TextSpan(
                    text: triggerLabel ?? current.label,
                    style: labelStyle ??
                        type.base.copyWith(
                            color: colors.foregroundSubtle,
                            fontWeight: FontWeight.w500),
                    children: [
                      if (triggerSuffix != null) ...[
                        const WidgetSpan(child: SizedBox(width: 5)),
                        TextSpan(
                          text: triggerSuffix,
                          style: suffixStyle ?? labelStyle,
                        ),
                      ],
                    ],
                  ),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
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


/// Solid outlined cube (video model glyph): hexagon outline plus the three
/// inner edges. Replaces the Material view_in_ar glyph, whose dashed corner
/// brackets read as a scan icon.
class _CubePainter extends CustomPainter {
  _CubePainter(this.color);
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.8
      ..strokeJoin = StrokeJoin.round
      ..strokeCap = StrokeCap.round;
    final hex = Path()
      ..moveTo(12, 2.5)
      ..lineTo(20.5, 7.25)
      ..lineTo(20.5, 16.75)
      ..lineTo(12, 21.5)
      ..lineTo(3.5, 16.75)
      ..lineTo(3.5, 7.25)
      ..close();
    canvas.drawPath(hex, p);
    canvas.drawPath(
        Path()
          ..moveTo(3.5, 7.25)
          ..lineTo(12, 12)
          ..lineTo(20.5, 7.25)
          ..moveTo(12, 12)
          ..lineTo(12, 21.5),
        p);
  }

  @override
  bool shouldRepaint(_CubePainter o) => o.color != color;
}
