import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';

/// Visible keyboard-focus ring (a11y rule G4). The original shows rings only
/// for :focus-visible; [Focus] with [FocusManager.highlightMode] gives the
/// same: the ring shows for keyboard/switch traversal, not for touch.
/// 2dp brand outline, >= 3:1 against the surfaces in both Zai themes.
class ReevFocusRing extends StatefulWidget {
  const ReevFocusRing({super.key, required this.child, this.borderRadius});
  final Widget child;
  final BorderRadius? borderRadius;

  @override
  State<ReevFocusRing> createState() => _ReevFocusRingState();
}

class _ReevFocusRingState extends State<ReevFocusRing> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final showRing =
        _focused &&
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: (f) => setState(() => _focused = f),
      child: DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          borderRadius: widget.borderRadius ?? context.shape.lgRadius,
          border: showRing
              ? Border.all(color: context.colors.brand, width: 2)
              : null,
        ),
        child: widget.child,
      ),
    );
  }
}
