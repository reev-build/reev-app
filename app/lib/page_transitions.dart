import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Horizontal slide between pages, mirrored in RTL. The incoming page enters
/// from the end edge while the outgoing page moves half a width the other
/// way. Used by [slideRoute] because go_router's plain `builder:` pages did
/// not animate inside the workspace ShellRoute (verified by
/// test/slide_transition_test.dart: x stayed 0 mid-transition).
Widget reevSlideTransition(
  BuildContext context,
  Animation<double> animation,
  Animation<double> secondaryAnimation,
  Widget child,
) {
  final rtl = Directionality.of(context) == TextDirection.rtl;
  final curved = CurvedAnimation(
    parent: animation,
    curve: Curves.easeOutCubic,
    reverseCurve: Curves.easeInCubic,
  );
  final secondary = CurvedAnimation(
    parent: secondaryAnimation,
    curve: Curves.easeOutCubic,
    reverseCurve: Curves.easeInCubic,
  );
  return SlideTransition(
    position: Tween<Offset>(
      begin: Offset.zero,
      end: Offset(rtl ? 0.3 : -0.3, 0),
    ).animate(secondary),
    child: SlideTransition(
      position: Tween<Offset>(
        begin: Offset(rtl ? -1.0 : 1.0, 0),
        end: Offset.zero,
      ).animate(curved),
      child: child,
    ),
  );
}

/// A [GoRoute] whose page slides (same `path` / `builder` as GoRoute).
GoRoute slideRoute({
  required String path,
  required Widget Function(BuildContext, GoRouterState) builder,
}) => GoRoute(
  path: path,
  pageBuilder: (c, s) => CustomTransitionPage<void>(
    key: s.pageKey,
    transitionDuration: const Duration(milliseconds: 280),
    reverseTransitionDuration: const Duration(milliseconds: 240),
    transitionsBuilder: reevSlideTransition,
    child: builder(c, s),
  ),
);
