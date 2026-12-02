import 'package:flutter/services.dart' show KeyUpEvent, LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';

import '../tokens/reev_legible.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';

/// 1dp divider in the border token. Directional insets.
class ReevDivider extends StatelessWidget {
  const ReevDivider({
    super.key,
    this.indent = 0,
    this.endIndent = 0,
    this.vertical = false,
  });
  final double indent;
  final double endIndent;
  final bool vertical;

  @override
  Widget build(BuildContext context) {
    final c = context.colors.border;
    if (vertical) return Container(width: 1, color: c);
    return Padding(
      padding: EdgeInsetsDirectional.only(start: indent, end: endIndent),
      child: Container(height: 1, color: c),
    );
  }
}

/// Tooltip: long-press on touch (default Flutter behavior), hover on
/// desktop. Colors from the tooltip tokens. Wraps the child in a 48dp-safe
/// semantic label.
class ReevTooltip extends StatelessWidget {
  const ReevTooltip({super.key, required this.message, required this.child});
  final String message;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Tooltip(
      message: message,
      triggerMode: TooltipTriggerMode.longPress,
      waitDuration: const Duration(
        milliseconds: 500,
      ), // token-ok: tooltip delay, not motion
      showDuration: const Duration(seconds: 3),
      decoration: BoxDecoration(
        color: colors.tooltip,
        borderRadius: context.shape.lgRadius,
      ),
      textStyle: context.typography.sm.copyWith(
        color: colors.tooltipForeground,
      ),
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s3,
        vertical: ReevSpacing.s2,
      ),
      child: child,
    );
  }
}

class ReevMenuItem<T> {
  const ReevMenuItem({
    required this.value,
    required this.label,
    this.icon,
    this.destructive = false,
  });
  final T value;
  final String label;
  final IconData? icon;
  final bool destructive;
}

/// Popup / context menu. FakeGlass surface look (menu token + glass border),
/// no blur. 48dp rows. Destructive items use the destructive color AND the
/// label (not color only).
class ReevMenu<T> extends StatelessWidget {
  const ReevMenu({
    super.key,
    required this.items,
    required this.onSelected,
    this.child,
    this.icon = Icons.more_vert,
    this.tooltip,
  });
  final List<ReevMenuItem<T>> items;
  final ValueChanged<T> onSelected;
  final Widget? child;
  final IconData icon;
  final String? tooltip;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final glass = context.glass;
    final typography = context.typography;
    return PopupMenuButton<T>(
      tooltip: tooltip,
      onSelected: onSelected,
      color: colors.menu,
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: context.shape.xlRadius,
        side: BorderSide(color: glass.surfaceBorder),
      ),
      shadowColor: const Color(0x66000000),
      menuPadding: const EdgeInsets.symmetric(vertical: 4),
      constraints: const BoxConstraints(minWidth: 180),
      icon: child == null ? Icon(icon, color: colors.foreground) : null,
      child: child,
      itemBuilder: (_) => [
        for (final i in items)
          PopupMenuItem<T>(
            value: i.value,
            height: ReevSpacing.minTouchTarget,
            child: Row(
              children: [
                if (i.icon != null) ...[
                  Icon(
                    i.icon,
                    size: 18,
                    color: i.destructive
                        ? colors.destructive
                        : colors.foregroundSubtle,
                  ),
                  const SizedBox(width: ReevSpacing.s3),
                ],
                Flexible(
                  child: Text(
                    i.label,
                    style: typography.base.copyWith(
                      color: i.destructive
                          ? context.legibleStatus(colors.destructive)
                          : colors.foreground,
                    ),
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

/// Drag handle between two panes. [onDelta] receives the change along the
/// main axis in logical px, already corrected for text direction for a
/// horizontal split (positive = grow the START pane). Keyboard: arrow keys
/// move by [step]. 48dp hit area around a 1dp line.
class ReevSplitDivider extends StatelessWidget {
  const ReevSplitDivider({
    super.key,
    required this.onDelta,
    this.axis = Axis.horizontal,
    this.step = 16,
    this.semanticLabel = 'Resize',
  });
  final ValueChanged<double> onDelta;

  /// Horizontal = panes side by side (vertical line).
  final Axis axis;
  final double step;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final horizontal = axis == Axis.horizontal;
    double fix(double d) => horizontal && rtl ? -d : d;
    final line = Container(
      width: horizontal ? 4 : 36,
      height: horizontal ? 36 : 4,
      decoration: BoxDecoration(
        color: colors.resizeHandle,
        borderRadius: BorderRadius.circular(context.shape.full),
      ),
    );
    return Semantics(
      label: semanticLabel,
      onIncrease: () => onDelta(fix(step)),
      onDecrease: () => onDelta(fix(-step)),
      child: Focus(
        onKeyEvent: (_, e) {
          if (e is KeyUpEvent) return KeyEventResult.ignored;
          final k = e.logicalKey;
          final inc = horizontal
              ? LogicalKeyboardKey.arrowRight
              : LogicalKeyboardKey.arrowDown;
          final dec = horizontal
              ? LogicalKeyboardKey.arrowLeft
              : LogicalKeyboardKey.arrowUp;
          if (k == inc) {
            onDelta(fix(step));
            return KeyEventResult.handled;
          }
          if (k == dec) {
            onDelta(fix(-step));
            return KeyEventResult.handled;
          }
          return KeyEventResult.ignored;
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onHorizontalDragUpdate: horizontal
              ? (d) => onDelta(fix(d.delta.dx))
              : null,
          onVerticalDragUpdate: horizontal ? null : (d) => onDelta(d.delta.dy),
          child: MouseRegion(
            cursor: horizontal
                ? SystemMouseCursors.resizeColumn
                : SystemMouseCursors.resizeRow,
            child: SizedBox(
              width: horizontal ? ReevSpacing.minTouchTarget : null,
              height: horizontal ? null : ReevSpacing.minTouchTarget,
              child: Center(child: line),
            ),
          ),
        ),
      ),
    );
  }
}

/// Scrollbar themed from tokens; thumb always at least 48dp-tall hit region
/// on touch is handled by the platform, here we set color/radius/thickness.
class ReevScrollbar extends StatelessWidget {
  const ReevScrollbar({super.key, required this.child, this.controller});
  final Widget child;
  final ScrollController? controller;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return ScrollbarTheme(
      data: ScrollbarThemeData(
        thumbColor: WidgetStatePropertyAll(colors.resizeHandle),
        radius: Radius.circular(context.shape.full),
        thickness: const WidgetStatePropertyAll(4),
        crossAxisMargin: 2,
      ),
      child: Scrollbar(controller: controller, child: child),
    );
  }
}
