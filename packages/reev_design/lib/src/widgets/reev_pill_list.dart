import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_spacing.dart';
import 'reev_focus.dart';
import 'reev_glass.dart';
import 'reev_motion_widgets.dart';
import '../tokens/reev_legible.dart';

/// Pill-strip tokens (compact density): every option is its own
/// fully rounded strip, no card with dividers, and the pitch between options
/// stays 48 (40 visual + 4 dp padding above and below, which is also the
/// 48 dp hit area).
abstract final class ReevPill {
  static const double height = 40;
  static const double hitHeight = ReevSpacing.minTouchTarget;
  static const double gap = 0; // pitch is carried by the hit padding
  static const double insetX = ReevSpacing.s4;
  static const double iconSize = 18;
}

/// Shape variety (compact density): not every row
/// is a pill. [pill] = fully rounded glass strip (settings options), [soft] =
/// 12dp glass card row (grouped content), [flat] = transparent 8dp row with a
/// selected/hover fill, no glass (sidebar, menus, file trees; matches the
/// original app's list rows).
enum ReevRowVariant { pill, soft, flat }

/// One option strip: leading icon, title, optional subtitle/value, trailing
/// widget (chevron, switch, check). Glass is FakeGlass (no blur layer).
class ReevPillRow extends StatelessWidget {
  const ReevPillRow({
    super.key,
    required this.title,
    this.subtitle,
    this.badge,
    this.leading,
    this.trailing,
    this.onTap,
    this.selected = false,
    this.semanticLabel,
    this.variant = ReevRowVariant.pill,
  });

  final ReevRowVariant variant;

  final String title;
  final String? subtitle;

  /// Small inline widget (badge/tag) flowing on the title line, wrapping to
  /// the next line only when it does not fit.
  final Widget? badge;
  final Widget? leading;
  final Widget? trailing;
  final VoidCallback? onTap;
  final bool selected;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final shape = context.shape;
    final two = subtitle != null;
    final radius = switch (variant) {
      ReevRowVariant.pill => shape.fullRadius,
      ReevRowVariant.soft => shape.xlRadius,
      ReevRowVariant.flat => shape.lgRadius,
    };
    Widget wrap(Widget inner) => variant == ReevRowVariant.flat
        ? DecoratedBox(
            decoration: BoxDecoration(
              color: selected ? colors.selected : const Color(0x00000000),
              borderRadius: radius,
            ),
            child: inner,
          )
        : ReevFakeGlass(borderRadius: radius, child: inner);
    final strip = wrap(
      Container(
        constraints: BoxConstraints(minHeight: ReevPill.height - 2),
        alignment: AlignmentDirectional.centerStart,
        padding: EdgeInsetsDirectional.symmetric(
          horizontal: ReevPill.insetX,
          vertical: two || badge != null ? ReevSpacing.s2 : 0,
        ),
        decoration: selected && variant != ReevRowVariant.flat
            ? BoxDecoration(
                borderRadius: radius,
                border: Border.all(color: colors.brand, width: 1.5),
              )
            : null,
        child: Row(
          children: [
            if (leading != null) ...[
              IconTheme.merge(
                data: IconThemeData(
                  size: ReevPill.iconSize,
                  color: colors.foregroundSubtle,
                ),
                child: leading!,
              ),
              const SizedBox(width: ReevSpacing.s2 + 2),
            ],
            Expanded(
              // Chrome stays start-aligned to the UI direction; each string
              // keeps its own first-strong reading order via BidiText.
              child: Directionality(
                textDirection: Directionality.of(context),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Wrap(
                      spacing: ReevSpacing.s2,
                      runSpacing: 2,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        BidiText(
                          title,
                          style: type.base.copyWith(
                            color: colors.foreground,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                        ?badge,
                      ],
                    ),
                    if (subtitle != null)
                      BidiText(
                        subtitle!,
                        style: type.sm.copyWith(
                          color: reevLegibleText(
                            colors.foregroundSubtle,
                            colors.background,
                            colors.foreground,
                          ),
                          height: 1.3,
                        ),
                      ),
                  ],
                ),
              ),
            ),
            if (trailing != null) ...[
              const SizedBox(width: ReevSpacing.s2),
              IconTheme.merge(
                data: IconThemeData(
                  size: ReevPill.iconSize,
                  color: colors.foregroundSubtle,
                ),
                child: trailing!,
              ),
            ],
          ],
        ),
      ),
    );
    return Semantics(
      container: true,
      button: onTap != null,
      selected: selected,
      label: semanticLabel,
      child: ReevFocusRing(
        borderRadius: radius,
        child: ReevPressable(
          onTap: onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: ReevPill.hitHeight),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 4),
              child: strip,
            ),
          ),
        ),
      ),
    );
  }
}

/// The section label of a [ReevPillList], exactly as the eager list renders
/// it. Exposed so a [ReevPillList.builder] (or any flat lazy list mixing
/// labels with rows) can pin the same label above its rows.
class ReevPillListLabel extends StatelessWidget {
  const ReevPillListLabel({super.key, required this.label});
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsetsDirectional.only(
        start: ReevSpacing.s4,
        bottom: ReevSpacing.s1,
        top: ReevSpacing.s2,
      ),
      child: Semantics(
        header: true,
        child: Text(
          label,
          style: context.typography.sm.copyWith(
            color: reevLegibleText(
              colors.foregroundSubtle,
              colors.background,
              colors.foreground,
            ),
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
    );
  }
}

/// A list of [ReevPillRow]s: separate strips, no dividers, optional section
/// label above. Use inside a ListView (shrinkWrap) or a Column.
///
/// The default constructor takes built children. [ReevPillList.builder]
/// takes a row closure instead: at or below [lazyThreshold] rows it builds
/// them all and shrink-wraps (the exact shape of the eager sheet list, so
/// the host hugs its content and the pixels are identical), and above the
/// threshold the rows go lazy inside a 0.7-screen cap, so a sheet built
/// around it cannot swallow the page. In an unbounded host the small path
/// behaves exactly like the children constructor.
class ReevPillList extends StatelessWidget {
  // ignore_for_file: prefer_initializing_formals
  const ReevPillList({super.key, this.label, required List<Widget> children})
    : _children = children,
      itemCount = null,
      itemBuilder = null;

  const ReevPillList.builder({
    super.key,
    this.label,
    required this.itemCount,
    required this.itemBuilder,
  }) : _children = null;

  final String? label;
  final List<Widget>? _children;
  final int? itemCount;
  final IndexedWidgetBuilder? itemBuilder;

  /// Every row is at least this tall: [ReevPill.hitHeight] plus the 4dp
  /// vertical padding above and below the strip.
  static const double minRowExtent = ReevPill.hitHeight + 8;

  /// At or below this many rows [ReevPillList.builder] builds every row and
  /// shrink-wraps (content height, identical to the eager list); above it
  /// the rows go lazy inside a 0.7-screen cap.
  static const int lazyThreshold = 12;

  @override
  Widget build(BuildContext context) {
    final built = _children;
    if (built != null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (label != null) ReevPillListLabel(label: label!),
          ...built,
        ],
      );
    }
    final count = itemCount!;
    final rowBuilder = itemBuilder!;
    final lbl = label;
    if (count <= lazyThreshold) {
      return ListView(
        shrinkWrap: true,
        children: [
          if (lbl != null) ReevPillListLabel(label: lbl),
          for (var i = 0; i < count; i++) rowBuilder(context, i),
        ],
      );
    }
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: 0.7 * MediaQuery.sizeOf(context).height,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (lbl != null) ReevPillListLabel(label: lbl),
          Flexible(
            child: ListView.builder(
              padding: EdgeInsets.zero,
              itemCount: count,
              itemBuilder: rowBuilder,
            ),
          ),
        ],
      ),
    );
  }
}

/// A content-sized list that stays lazy. A plain `ListView(shrinkWrap: true)`
/// builds every row to measure itself. This one knows each row is at least
/// [minItemExtent] tall: when the rows certainly overflow the available
/// height it is an ordinary lazy ListView that fills that height (the same
/// size shrink-wrapping would have produced), and only a list short enough to
/// fit shrink-wraps, which is cheap by definition.
class ReevLazyShrinkList extends StatelessWidget {
  const ReevLazyShrinkList.builder({
    super.key,
    required this.itemCount,
    required this.itemBuilder,
    required this.minItemExtent,
    this.padding,
    this.lazyCount,
  });
  final int itemCount;
  final IndexedWidgetBuilder itemBuilder;
  final double minItemExtent;
  final EdgeInsetsGeometry? padding;

  /// Item count used for the overflow estimate when it differs from
  /// [itemCount]: a flat list that mixes a few static blocks with data rows
  /// passes only its data-row count here, so the statics (some shorter than
  /// [minItemExtent]) never inflate the estimate. Every data row must still
  /// be at least [minItemExtent] tall.
  final int? lazyCount;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, box) {
        final overflows = box.maxHeight.isFinite &&
            (lazyCount ?? itemCount) * minItemExtent >= box.maxHeight;
        return ListView.builder(
          shrinkWrap: !overflows,
          padding: padding,
          itemCount: itemCount,
          itemBuilder: itemBuilder,
        );
      },
    );
  }
}
