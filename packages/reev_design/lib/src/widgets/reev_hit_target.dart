import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

/// Grows the hit-test area AND the semantics rect of [child] to at least
/// [minSize] x [minSize] without changing layout or paint (goldens stay stable).
/// Descendant semantics are merged into one node whose rect is the enlarged box,
/// so tap-target guidelines measure 44. Put it OUTSIDE any Semantics wrapper of
/// the control.
///
/// This is the one implementation. It started as two copies, one in
/// reev_session_pane and one in reev_file_explorer, because the design system
/// had no answer for "the visual is 33dp but the target must be 44"; the row
/// needed a third, which is where three copies stop being a coincidence. Both
/// packages now re-export this one.
class MinHitTarget extends SingleChildRenderObjectWidget {
  const MinHitTarget({super.key, this.minSize = 44, required Widget child})
      : super(child: child);
  final double minSize;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      RenderMinHitTarget(minSize);

  @override
  void updateRenderObject(
      BuildContext context, RenderMinHitTarget renderObject) {
    renderObject.minSize = minSize;
  }
}

class RenderMinHitTarget extends RenderProxyBox {
  RenderMinHitTarget(this._minSize);
  double _minSize;
  set minSize(double v) {
    if (v == _minSize) return;
    _minSize = v;
    markNeedsSemanticsUpdate();
  }

  Rect get _expanded {
    final w = size.width < _minSize ? _minSize : size.width;
    final h = size.height < _minSize ? _minSize : size.height;
    return Rect.fromCenter(
        center: size.center(Offset.zero), width: w, height: h);
  }

  @override
  void performLayout() {
    super.performLayout();
    markNeedsSemanticsUpdate();
  }

  @override
  bool hitTest(BoxHitTestResult result, {required Offset position}) {
    if (!_expanded.contains(position)) return false;
    // Rect/size.contains is half-open, so clamp just inside the child.
    const eps = 0.01;
    final clamped = Offset(
      position.dx.clamp(0.0, size.width - eps).toDouble(),
      position.dy.clamp(0.0, size.height - eps).toDouble(),
    );
    final hit = child?.hitTest(result, position: clamped) ?? false;
    if (hit) result.add(BoxHitTestEntry(this, position));
    return hit;
  }

  @override
  Rect get semanticBounds => _expanded;

  @override
  void describeSemanticsConfiguration(SemanticsConfiguration config) {
    super.describeSemanticsConfiguration(config);
    config
      ..isSemanticBoundary = true
      ..isMergingSemanticsOfDescendants = true;
  }
}
