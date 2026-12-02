import 'dart:ui' show DisplayFeature, DisplayFeatureType, DisplayFeatureState;

import 'package:material_ui/material_ui.dart';

/// Adaptive breakpoints (logical dp). Width classes follow the Material
/// window size classes, with one REEV addition: [twoPane] (720) is where the
/// session and files panes sit side by side.
abstract final class ReevBreakpoints {
  /// Phones in portrait. Below this: single pane, bottom navigation.
  static const double medium = 600;

  /// Session + files side by side from here (large phones in landscape,
  /// small tablets, unfolded foldables).
  static const double twoPane = 720;

  /// Wide tablets, desktop windows: sidebar can stay open next to two panes.
  static const double expanded = 1100;

  /// Landscape phones are short: below this height chrome shrinks.
  static const double compactHeight = 480;

  /// Longest comfortable text line for chat/reading content.
  static const double readableWidth = 720;

  /// Secondary pane (files) width limits and default share of the window.
  static const double secondaryMin = 320;
  static const double secondaryMax = 560;
  static const double secondaryFraction = 0.4;
}

enum ReevWidthClass { compact, medium, twoPane, expanded }

enum ReevHeightClass { compact, regular }

/// How a fold or hinge splits the window.
enum ReevFoldAxis {
  /// Vertical fold line: panes sit left/right of it ("book" posture).
  vertical,

  /// Horizontal fold line: panes stack above/below it ("table top").
  horizontal,
}

class ReevFold {
  const ReevFold(this.bounds, this.axis, {required this.occludes});
  final Rect bounds;
  final ReevFoldAxis axis;

  /// True when the hinge covers pixels (a physical gap), false for a flexible
  /// display fold.
  final bool occludes;
}

/// What the window looks like right now.
class ReevWindow {
  const ReevWindow({
    required this.size,
    required this.widthClass,
    required this.heightClass,
    required this.landscape,
    this.fold,
  });

  final Size size;
  final ReevWidthClass widthClass;
  final ReevHeightClass heightClass;
  final bool landscape;
  final ReevFold? fold;

  bool get isTwoPane =>
      widthClass == ReevWidthClass.twoPane ||
      widthClass == ReevWidthClass.expanded ||
      fold != null;

  static ReevWidthClass widthClassOf(double w) => w >= ReevBreakpoints.expanded
      ? ReevWidthClass.expanded
      : w >= ReevBreakpoints.twoPane
      ? ReevWidthClass.twoPane
      : w >= ReevBreakpoints.medium
      ? ReevWidthClass.medium
      : ReevWidthClass.compact;

  /// First separating fold/hinge among [features], or null.
  static ReevFold? foldOf(List<DisplayFeature> features, Size size) {
    for (final f in features) {
      final fold =
          f.type == DisplayFeatureType.fold ||
          f.type == DisplayFeatureType.hinge;
      if (!fold) continue;
      if (f.state == DisplayFeatureState.postureFlat ||
          f.state == DisplayFeatureState.postureHalfOpened ||
          f.state == DisplayFeatureState.unknown) {
        final b = f.bounds;
        final vertical = b.height >= b.width;
        // A fold must actually cross the window to split it.
        final crosses = vertical
            ? b.height >= size.height * 0.9
            : b.width >= size.width * 0.9;
        if (!crosses) continue;
        return ReevFold(
          b,
          vertical ? ReevFoldAxis.vertical : ReevFoldAxis.horizontal,
          occludes: f.type == DisplayFeatureType.hinge || b.shortestSide > 0,
        );
      }
    }
    return null;
  }

  static ReevWindow of(BuildContext context) {
    final mq = MediaQuery.of(context);
    return fromMediaQuery(mq);
  }

  static ReevWindow fromMediaQuery(MediaQueryData mq) {
    final s = mq.size;
    return ReevWindow(
      size: s,
      widthClass: widthClassOf(s.width),
      heightClass: s.height < ReevBreakpoints.compactHeight
          ? ReevHeightClass.compact
          : ReevHeightClass.regular,
      landscape: s.width > s.height,
      fold: foldOf(mq.displayFeatures, s),
    );
  }
}

/// Side safe-area (display cutout, rounded corners in landscape) as
/// directional insets, so the same code is right in LTR and RTL.
EdgeInsetsDirectional reevSideInsets(BuildContext context) {
  final p = MediaQuery.viewPaddingOf(context);
  final rtl = Directionality.of(context) == TextDirection.rtl;
  return EdgeInsetsDirectional.only(
    start: rtl ? p.right : p.left,
    end: rtl ? p.left : p.right,
  );
}
