import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';

enum ReevBadgeStatus { success, warning, destructive, progress, idle }

/// Status badge (design-system-foundations 5.1). Never color alone:
/// every status pairs its color with an icon (a11y rule 3).
class ReevBadge extends StatelessWidget {
  const ReevBadge({super.key, required this.status, required this.label});

  final ReevBadgeStatus status;
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final shape = context.shape;
    final (Color bg, Color fg, IconData icon) = switch (status) {
      ReevBadgeStatus.success => (
        colors.successSurface,
        colors.successSurfaceForeground,
        Icons.check_circle,
      ),
      ReevBadgeStatus.warning => (
        colors.warningSurface,
        colors.warningSurfaceForeground,
        Icons.warning_amber,
      ),
      ReevBadgeStatus.destructive => (
        colors.destructiveSurface,
        colors.destructiveSurfaceForeground,
        Icons.error,
      ),
      ReevBadgeStatus.progress => (
        colors.progressSurface,
        colors.progressSurfaceForeground,
        Icons.timelapse,
      ),
      ReevBadgeStatus.idle => (
        colors.idleTaskSurface,
        colors.idleTask,
        Icons.pause_circle,
      ),
    };
    // Badge text must reach WCAG AA on its own surface: the light-theme idle
    // pair (idleTask on idleTaskSurface) is only about 3:1. Correct toward
    // the page foreground; pairs that already pass are returned unchanged.
    final effectiveBg = Color.lerp(colors.background, bg, bg.a)!;
    final legibleFg = reevLegibleOn(
      Color.lerp(bg, fg, fg.a)!,
      effectiveBg,
      colors.foreground,
    );
    return Semantics(
      label: label,
      // The icon is decorative and the text repeats the label, so a merged node
      // around the badge would otherwise announce the label twice.
      excludeSemantics: true,
      child: Container(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s2,
          vertical: ReevSpacing.s1 / 2,
        ),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: BorderRadius.circular(shape.full),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 12, color: legibleFg),
            const SizedBox(width: ReevSpacing.s1),
            Flexible(
              // A badge is one line. Given less room than the label needs it
              // truncates; wrapping it or letting it push the row's other
              // children off the edge are both worse than "Sta…".
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: typography.sm.copyWith(color: legibleFg),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
