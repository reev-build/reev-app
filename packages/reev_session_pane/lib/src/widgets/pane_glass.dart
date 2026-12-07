import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Glass card (user ruling: full glassmorphism, no extra blur layers): an
/// underlay at the shared underlayAlpha token (page text behind is illegible)
/// plus ReevFakeGlass. Rounded ends, no BackdropFilter.
class PaneCard extends StatelessWidget {
  const PaneCard(
      {super.key,
      required this.child,
      this.padding = const EdgeInsets.all(12),
      this.radius = 22,
      this.shadow = true,
      this.flat = false});
  final Widget child;
  final EdgeInsetsGeometry padding;
  final double radius;
  final bool shadow;

  /// Flat fill (original composer): colors.input with the input border, no sheen.
  final bool flat;

  @override
  Widget build(BuildContext context) {
    final r = BorderRadius.circular(radius);
    if (flat) {
      return DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: r,
          color: context.colors.input,
          border: Border.all(color: context.colors.inputBorder),
        ),
        child: Padding(padding: padding, child: child),
      );
    }
    return ReevOutsideShadow(
      radius: r,
      shadows: shadow ? context.glass.headerShadow : const [],
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: r,
          color: context.colors.background
              .withValues(alpha: context.glass.underlayAlpha),
        ),
        child: ReevFakeGlass(borderRadius: r, padding: padding, child: child),
      ),
    );
  }
}
