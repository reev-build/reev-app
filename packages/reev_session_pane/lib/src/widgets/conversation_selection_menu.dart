import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// The selection action the reference shows over a passage it will quote
/// (`SelectionActionMenu`, packages/ui/src/v4/SelectionActionMenu.tsx:67-70 @
/// REEV archive 2026-12-01 (copy c7735821, 26,141 files)).
///
/// Flutter places this surface at the selection's anchors itself, so the widget
/// only owns what is inside it: one action, or the limit line the reference
/// shows instead of the action when the passage is longer than a selection may
/// carry (`SelectionActionMenu.tsx:57-59`).
class ConversationSelectionMenu extends StatelessWidget {
  const ConversationSelectionMenu({
    super.key,
    this.actionLabel,
    this.onAction,
    this.limitLine,
  }) : assert(
          (actionLabel != null && onAction != null) || limitLine != null,
          'the menu is either an action or a limit line',
        );

  final String? actionLabel;
  final VoidCallback? onAction;

  /// Shown instead of the action; the passage is too long to quote.
  final String? limitLine;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    final limit = limitLine;
    return Material(
      color: colors.card,
      elevation: 3,
      borderRadius: context.shape.lgRadius,
      clipBehavior: Clip.antiAlias,
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: context.shape.lgRadius,
          border: Border.all(color: colors.border),
        ),
        child: limit != null
            ? ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 260),
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: ReevSpacing.s3,
                    vertical: ReevSpacing.s2,
                  ),
                  child: Text(
                    limit,
                    key: const Key('selection-limit'),
                    style: t.xs.copyWith(
                      color: colors.foregroundSubtle,
                      height: 1.35,
                    ),
                  ),
                ),
              )
            : ReevPressable(
                key: const Key('selection-add'),
                onTap: onAction,
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: ReevSpacing.s3,
                    vertical: ReevSpacing.s2,
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.add_comment_outlined,
                        size: 16,
                        color: colors.foreground,
                      ),
                      const SizedBox(width: ReevSpacing.s2),
                      Text(
                        actionLabel!,
                        style: t.sm.copyWith(
                          color: colors.foreground,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
      ),
    );
  }
}
