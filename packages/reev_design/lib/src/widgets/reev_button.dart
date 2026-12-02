import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_focus.dart';

enum ReevButtonVariant { primary, secondary, ghost, destructive, glass }

/// pill (default) or rounded (md-radius rectangle, original quick-action chips).
enum ReevButtonShape { pill, rounded }

/// compact: 32dp visual pill inside a 44dp tap box (original min-h-11 floor),
/// for banners, row actions and dense toolbars.
enum ReevButtonSize {
  /// Visual height 38 (was 44-48). Hit area stays 44 via padding.
  regular,

  /// Visual height 30 for banner/inline actions. Hit area stays 44.
  compact;

  static const double regularHeight = 38;
  static const double compactHeight = 30;
}

/// P0 button primitive (design-system-foundations 5.1).
/// 48 dp minimum height (a11y rule 1), directional padding, visible focus
/// ring (rule 6: the web's global focus-ring removal is NOT copied).
class ReevButton extends StatelessWidget {
  const ReevButton({
    super.key,
    required this.label,
    this.onPressed,
    this.icon,
    this.variant = ReevButtonVariant.primary,
    this.size = ReevButtonSize.regular,
    this.expand = false,
    this.shape = ReevButtonShape.pill,
    this.autofocus = false,
  });

  final String label;
  final VoidCallback? onPressed;
  final Widget? icon;
  final ReevButtonVariant variant;
  final ReevButtonSize size;
  final ReevButtonShape shape;

  /// Puts keyboard focus on the button itself (not a wrapper), so Enter/Space
  /// activate it and the focus ring shows. Used for the safe action of a
  /// destructive confirm.
  final bool autofocus;

  /// Fill the available width (use inside Expanded or a stretched column).
  final bool expand;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final tokens = context.shape;
    final radius = shape == ReevButtonShape.pill
        ? tokens.fullRadius
        : tokens.mdRadius;
    final (Color bg, Color fg, Border? border) = switch (variant) {
      ReevButtonVariant.primary => (
        colors.primary,
        colors.primaryForeground,
        null,
      ),
      ReevButtonVariant.secondary => (
        colors.secondary,
        colors.foreground,
        null,
      ),
      ReevButtonVariant.ghost => (
        const Color(0x00000000),
        colors.foreground,
        Border.all(color: colors.border),
      ),
      ReevButtonVariant.destructive => (
        colors.destructive,
        colors.destructiveForeground,
        null,
      ),
      ReevButtonVariant.glass => (
        context.glass.surfaceFill(
          MediaQuery.maybeOf(context)?.highContrast ?? false,
        ),
        colors.foreground,
        Border.all(color: context.glass.surfaceBorder),
      ),
    };
    final compact = size == ReevButtonSize.compact;
    final style = (compact ? typography.caption : typography.base).copyWith(
      color: fg,
    );
    final child = Container(
      constraints: BoxConstraints(
        minHeight: compact
            ? ReevButtonSize.compactHeight
            : ReevButtonSize.regularHeight,
      ),
      padding: EdgeInsetsDirectional.symmetric(
        horizontal: compact ? ReevSpacing.s3 : ReevSpacing.s4,
      ),
      decoration: BoxDecoration(
        color: bg,
        borderRadius: radius,
        border: border,
      ),
      child: Row(
        mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          if (icon != null) ...[
            IconTheme.merge(
              data: IconThemeData(color: fg, size: 18),
              child: icon!,
            ),
            const SizedBox(width: ReevSpacing.s2),
          ],
          Flexible(
            child: Text(label, style: style, overflow: TextOverflow.ellipsis),
          ),
        ],
      ),
    );
    final pill = ReevFocusRing(
      child: Material(
        color: const Color(0x00000000),
        borderRadius: radius,
        child: InkWell(
          onTap: onPressed,
          autofocus: autofocus,
          borderRadius: radius,
          hoverColor: colors.hover,
          focusColor: colors.selected,
          child: child,
        ),
      ),
    );
    return Semantics(
      button: true,
      enabled: onPressed != null,
      label: label,
      excludeSemantics: true,
      onTap: onPressed,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onPressed,
        child: ConstrainedBox(
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
            minWidth: ReevSpacing.minTouchTarget,
          ),
          // A disabled button must look disabled (it was indistinguishable).
          child: Opacity(
            opacity: onPressed == null ? 0.45 : 1,
            child: expand
                ? Center(
                    child: SizedBox(width: double.infinity, child: pill),
                  )
                : Center(widthFactor: 1, child: pill),
          ),
        ),
      ),
    );
  }
}
