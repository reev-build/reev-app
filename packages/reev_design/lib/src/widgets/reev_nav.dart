import 'dart:ui' show ImageFilter;

import 'package:material_ui/material_ui.dart';

import '../tokens/reev_legible.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_glass.dart';

class ReevNavItem {
  const ReevNavItem({required this.icon, required this.label, this.badge});
  final IconData icon;
  final String label;

  /// Optional dot/count badge (never color alone: count is text).
  final int? badge;
}

/// Floating bottom nav: the second (and last) real-blur layer. Same recipe
/// as [ReevGlassHeader]: one BackdropFilter, sigma capped, opaque tint under
/// highContrast, shadow on an outer wrapper so it is clipped outside the pill.
/// Pages pad their bottom by [ReevGlass.headerSpace]-equivalent
/// (navHeight + gap + safe area).
class ReevGlassNavBar extends StatelessWidget {
  const ReevGlassNavBar({
    super.key,
    required this.items,
    required this.currentIndex,
    required this.onSelected,
    this.blurSigma,
  });

  final List<ReevNavItem> items;
  final int currentIndex;
  final ValueChanged<int> onSelected;
  final double? blurSigma;

  @override
  Widget build(BuildContext context) {
    final glass = context.glass;
    final colors = context.colors;
    final typography = context.typography;
    final highContrast = MediaQuery.maybeOf(context)?.highContrast ?? false;
    final sigma = glass.clampSigma(blurSigma ?? glass.blurSigma);
    final bottomInset = MediaQuery.viewPaddingOf(context).bottom;

    // Nav labels stop growing at 1.3x (standard bottom-nav practice); at 2.0x
    // they would truncate. Icons + semantics still carry the full label.
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.3);
    final bar = MediaQuery(
      data: MediaQuery.of(context).copyWith(textScaler: scaler),
      child: Container(
        constraints: BoxConstraints(minHeight: glass.headerHeight + 8),
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 6,
          vertical: 4,
        ),
        decoration: BoxDecoration(
          color: glass.headerFill(highContrast),
          borderRadius: BorderRadius.circular(glass.headerRadius),
          border: Border.all(color: glass.headerBorder),
        ),
        foregroundDecoration: BoxDecoration(
          borderRadius: BorderRadius.circular(glass.headerRadius),
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: const Alignment(0, -0.6),
            colors: [
              glass.headerHighlight,
              glass.headerHighlight.withValues(alpha: 0),
            ],
          ),
        ),
        child: Row(
          children: [
            for (var i = 0; i < items.length; i++)
              Expanded(
                child: _NavButton(
                  item: items[i],
                  selected: i == currentIndex,
                  onTap: () => onSelected(i),
                  activeColor: colors.brand,
                  inactiveColor: colors.foregroundSubtle,
                  pillColor: colors.selected,
                  style: typography.sm,
                ),
              ),
          ],
        ),
      ),
    );

    return PositionedDirectional(
      bottom: bottomInset + glass.headerTop + 6,
      start: glass.headerGap,
      end: glass.headerGap,
      child: RepaintBoundary(
        child: ReevOutsideShadow(
          radius: BorderRadius.circular(glass.headerRadius),
          shadows: glass.headerShadow,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(glass.headerRadius),
            child: highContrast
                ? bar
                : BackdropFilter(
                    filter: ImageFilter.blur(sigmaX: sigma, sigmaY: sigma),
                    child: bar,
                  ),
          ),
        ),
      ),
    );
  }
}

class _NavButton extends StatelessWidget {
  const _NavButton({
    required this.item,
    required this.selected,
    required this.onTap,
    required this.activeColor,
    required this.inactiveColor,
    required this.pillColor,
    required this.style,
  });

  final ReevNavItem item;
  final bool selected;
  final VoidCallback onTap;
  final Color activeColor;
  final Color inactiveColor;
  final Color pillColor;
  final TextStyle style;

  @override
  Widget build(BuildContext context) {
    final color = selected ? activeColor : inactiveColor;
    final motion = context.motion;
    return Semantics(
      button: true,
      selected: selected,
      label: item.label,
      onTap: onTap,
      excludeSemantics: true,

      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(context.glass.headerRadius - 4),
        child: AnimatedContainer(
          duration: motion.effective(motion.base),
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
          ),
          padding: const EdgeInsetsDirectional.symmetric(vertical: 4),
          decoration: BoxDecoration(
            color: selected ? pillColor : const Color(0x00000000),
            borderRadius: BorderRadius.circular(context.glass.headerRadius - 4),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Stack(
                clipBehavior: Clip.none,
                children: [
                  Icon(item.icon, size: 22, color: color),
                  if (item.badge != null)
                    PositionedDirectional(
                      top: -4,
                      end: -10,
                      child: Text(
                        '${item.badge}',
                        style: style.copyWith(
                          color: context.legibleStatus(
                            context.colors.destructive,
                          ),
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: 2),
              Text(
                item.label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: style.copyWith(
                  color: color,
                  fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
