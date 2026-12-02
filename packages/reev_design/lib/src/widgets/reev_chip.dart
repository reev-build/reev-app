import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_motion_widgets.dart';

/// Composer chip / mention pill kinds. Colors are the domain node colors
/// (design-system-foundations 3.3). Icons never imply direction.
enum ReevChipKind { file, skill, command, subagent, session, plugin }

class ReevChip extends StatelessWidget {
  const ReevChip({
    super.key,
    required this.kind,
    required this.label,
    this.onDeleted,
    this.deleteTooltip,
  }) : assert(
         onDeleted == null || deleteTooltip != null,
         'A deletable chip needs a deleteTooltip (localized) for semantics.',
       );

  final ReevChipKind kind;
  final String label;
  final VoidCallback? onDeleted;

  /// Localized tooltip/semantics label for the delete affordance. Required
  /// when [onDeleted] is set (kit rule: no English fallback strings).
  final String? deleteTooltip;

  @override
  Widget build(BuildContext context) {
    final domain = context.domainColors;
    final typography = context.typography;
    final shape = context.shape;
    final (Color bg, Color fg, IconData icon) = switch (kind) {
      ReevChipKind.file => (
        domain.fileNode,
        domain.fileNodeForeground,
        Icons.insert_drive_file_outlined,
      ),
      ReevChipKind.skill => (
        domain.skillNode,
        domain.skillNodeForeground,
        Icons.auto_awesome,
      ),
      ReevChipKind.command => (
        domain.commandNode,
        domain.commandNodeForeground,
        Icons.terminal,
      ),
      ReevChipKind.subagent => (
        domain.subagentNode,
        domain.subagentNodeForeground,
        Icons.smart_toy_outlined,
      ),
      ReevChipKind.session => (
        domain.sessionNode,
        domain.sessionNodeForeground,
        Icons.forum_outlined,
      ),
      ReevChipKind.plugin => (
        domain.pluginNode,
        domain.pluginNodeForeground,
        Icons.extension_outlined,
      ),
    };
    return Semantics(
      label: label,
      child: Container(
        padding: const EdgeInsetsDirectional.only(
          start: ReevSpacing.s2,
          end: ReevSpacing.s1,
          top: 2,
          bottom: 2,
        ),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: BorderRadius.circular(shape.full),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 13, color: fg),
            const SizedBox(width: ReevSpacing.s1),
            Flexible(
              child: Text(
                label,
                style: typography.sm.copyWith(color: fg),
                overflow: TextOverflow.ellipsis,
              ),
            ),
            if (onDeleted != null) ...[
              const SizedBox(width: ReevSpacing.s1),
              // 28dp opaque hit box (largest that fits an inline chip), press
              // dim, and a real button semantic with the localized tooltip.
              Semantics(
                button: true,
                label: deleteTooltip,
                child: Tooltip(
                  message: deleteTooltip!,
                  child: ReevPressable(
                    onTap: onDeleted,
                    child: SizedBox.square(
                      dimension: 28,
                      child: Center(
                        child: Icon(Icons.close, size: 14, color: fg),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
