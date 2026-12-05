import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Horizontal slide between pages, mirrored in RTL, matching the design
/// system's reference page motion ([reevPageSlideTransition]): the incoming
/// page slides in from the end edge by 22% of the width while fading, and
/// the outgoing page drifts a little the other way. Kept as a
/// CustomTransitionPage because go_router's plain `builder:` pages did not
/// animate inside the workspace ShellRoute (verified by
/// test/slide_transition_test.dart: x stayed 0 mid-transition).
Widget reevSlideTransition(
  BuildContext context,
  Animation<double> animation,
  Animation<double> secondaryAnimation,
  Widget child,
) => reevPageSlideTransition(context, animation, secondaryAnimation, child);

/// A [GoRoute] whose page slides (same `path` / `builder` as GoRoute).
GoRoute slideRoute({
  required String path,
  required Widget Function(BuildContext, GoRouterState) builder,
}) => GoRoute(
  path: path,
  pageBuilder: (c, s) => CustomTransitionPage<void>(
    key: s.pageKey,
    transitionDuration: ReevMotion.pageD,
    reverseTransitionDuration: ReevMotion.baseD,
    transitionsBuilder: reevSlideTransition,
    child: builder(c, s),
  ),
);
