import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_motion_widgets.dart';

/// Switch with a 48dp touch target, label slot, on/off semantics, and a
/// visible focus ring. The thumb carries a check/dash glyph so state is not
/// color alone. Direction-aware: the thumb travels toward the end edge.
class ReevSwitch extends StatelessWidget {
  const ReevSwitch({
    super.key,
    required this.value,
    required this.onChanged,
    this.label,
    this.dense = false,
    this.semanticLabel,
  });

  /// Spoken label when no visible [label] is shown (pill rows).
  final String? semanticLabel;

  /// Smaller track (36x22) for pill rows; hit area stays 44.
  final bool dense;

  final bool value;
  final ValueChanged<bool>? onChanged;
  final String? label;

  static const double trackWidth = 44;
  static const double trackHeight = 26;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final motion = context.motion;
    final typography = context.typography;
    final enabled = onChanged != null;
    final track = AnimatedContainer(
      duration: motion.effective(motion.fast),
      curve: motion.curve,
      width: dense ? 36 : trackWidth,
      height: dense ? 22 : trackHeight,
      padding: EdgeInsets.all(dense ? 2.5 : 3),
      alignment: AlignmentDirectional(value ? 1 : -1, 0),
      decoration: BoxDecoration(
        color: value ? colors.brand : colors.border,
        borderRadius: BorderRadius.circular(context.shape.full),
        border: Border.all(color: value ? colors.brand : colors.borderHover),
      ),
      child: Container(
        width: dense ? 16 : 20,
        height: dense ? 16 : 20,
        decoration: BoxDecoration(
          color: value ? colors.primaryForeground : colors.foregroundSubtle,
          shape: BoxShape.circle,
        ),
        child: Icon(
          value ? Icons.check : Icons.remove,
          size: dense ? 11 : 14,
          color: value ? colors.brand : colors.background,
        ),
      ),
    );
    return Semantics(
      toggled: value,
      enabled: enabled,
      label: label ?? semanticLabel,
      child: Opacity(
        opacity: enabled ? 1 : 0.5,
        child: InkWell(
          onTap: enabled
              ? () {
                  // Toggles tick (ReevHapticKind doctrine).
                  ReevHaptics.fire(ReevHapticKind.selection);
                  onChanged!(!value);
                }
              : null,
          borderRadius: context.shape.lgRadius,
          focusColor: colors.brand.withValues(alpha: 0.2),
          child: ConstrainedBox(
            constraints: BoxConstraints(
              minHeight: dense
                  ? ReevSpacing.minTouchTarget
                  : ReevSpacing.minTouchTarget,
              minWidth: dense
                  ? ReevSpacing.minTouchTarget
                  : ReevSpacing.minTouchTarget,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (label != null)
                  Flexible(
                    child: Padding(
                      padding: const EdgeInsetsDirectional.only(
                        end: ReevSpacing.s3,
                      ),
                      child: Text(
                        label!,
                        style: typography.base.copyWith(
                          color: colors.foreground,
                        ),
                      ),
                    ),
                  ),
                track,
              ],
            ),
          ),
        ),
      ),
    );
  }
}
