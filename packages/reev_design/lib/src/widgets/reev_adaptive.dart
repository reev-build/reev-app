import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../tokens/reev_adaptive.dart';
import 'reev_layout_widgets.dart';

/// Centers [child] and limits it to a readable line length on wide panes
/// (chat, markdown). On phones it fills the width.
class ReevReadableWidth extends StatelessWidget {
  const ReevReadableWidth({
    super.key,
    required this.child,
    this.maxWidth = ReevBreakpoints.readableWidth,
  });
  final Widget child;
  final double maxWidth;

  @override
  Widget build(BuildContext context) => Align(
    alignment: AlignmentDirectional.topCenter,
    child: ConstrainedBox(
      constraints: BoxConstraints(maxWidth: maxWidth),
      child: child,
    ),
  );
}

/// Session + files layout. Below 720 dp (and with no fold) only [primary]
/// shows; [secondary] is shown alone when [showSecondaryWhenNarrow] is true
/// (the phone "files" page). From 720 dp both show side by side with
/// [primary] at the start edge (right in RTL), a draggable divider, and a
/// secondary width of 40% clamped to 320-560. A vertical fold or hinge
/// splits the panes along it with no divider; a horizontal fold stacks
/// them above and below it.
class ReevTwoPane extends StatefulWidget {
  const ReevTwoPane({
    super.key,
    required this.primary,
    required this.secondary,
    this.showSecondaryWhenNarrow = false,
    this.resizeLabel = 'Resize panes',
    this.onSecondaryWidthChanged,
    this.initialSecondaryWidth,
  });

  final Widget primary;
  final Widget secondary;
  final bool showSecondaryWhenNarrow;
  final String resizeLabel;
  final ValueChanged<double>? onSecondaryWidthChanged;

  /// Persisted width from last time (dp). Null = default share.
  final double? initialSecondaryWidth;

  @override
  State<ReevTwoPane> createState() => _ReevTwoPaneState();
}

class _ReevTwoPaneState extends State<ReevTwoPane> {
  double? _width;

  @override
  void initState() {
    super.initState();
    _width = widget.initialSecondaryWidth;
  }

  double _clamp(double w, double total) => w.clamp(
    ReevBreakpoints.secondaryMin,
    math.min(
      ReevBreakpoints.secondaryMax,
      total - ReevBreakpoints.secondaryMin,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final win = ReevWindow.of(context);
    final fold = win.fold;
    if (!win.isTwoPane) {
      return widget.showSecondaryWhenNarrow ? widget.secondary : widget.primary;
    }
    final rtl = Directionality.of(context) == TextDirection.rtl;
    if (fold != null) {
      final b = fold.bounds;
      if (fold.axis == ReevFoldAxis.vertical) {
        // Panes in reading order; the hinge gap is physical, so no divider.
        final startEdge = rtl ? win.size.width - b.right : b.left;
        final gap = fold.occludes ? b.width : 0.0;
        return Row(
          children: [
            SizedBox(width: startEdge, child: widget.primary),
            SizedBox(width: gap),
            Expanded(child: widget.secondary),
          ],
        );
      }
      return Column(
        children: [
          SizedBox(height: b.top, child: widget.primary),
          SizedBox(height: fold.occludes ? b.height : 0),
          Expanded(child: widget.secondary),
        ],
      );
    }
    return LayoutBuilder(
      builder: (context, box) {
        final total = box.maxWidth;
        final w = _clamp(
          _width ?? total * ReevBreakpoints.secondaryFraction,
          total,
        );
        return Row(
          children: [
            Expanded(child: widget.primary),
            ReevSplitDivider(
              semanticLabel: widget.resizeLabel,
              // Positive delta grows the START pane, so the secondary
              // (end) pane shrinks.
              onDelta: (d) {
                setState(() => _width = _clamp(w - d, total));
                widget.onSecondaryWidthChanged?.call(_width!);
              },
            ),
            SizedBox(width: w, child: widget.secondary),
          ],
        );
      },
    );
  }
}

/// Applies landscape-phone adjustments: side safe-area insets as
/// directional padding, so content never sits under a cutout.
class ReevSafeSides extends StatelessWidget {
  const ReevSafeSides({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      Padding(padding: reevSideInsets(context), child: child);
}

/// Builder that hands over the current [ReevWindow] and rebuilds when the
/// size, orientation or fold changes.
class ReevAdaptiveBuilder extends StatelessWidget {
  const ReevAdaptiveBuilder({super.key, required this.builder});
  final Widget Function(BuildContext context, ReevWindow window) builder;

  @override
  Widget build(BuildContext context) =>
      builder(context, ReevWindow.of(context));
}
