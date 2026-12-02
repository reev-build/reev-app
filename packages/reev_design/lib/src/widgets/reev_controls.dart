import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';

Widget _labelled(BuildContext context, Widget control, String? label) {
  final colors = context.colors;
  final typography = context.typography;
  return Row(
    mainAxisSize: MainAxisSize.min,
    children: [
      control,
      if (label != null)
        Flexible(
          child: Padding(
            padding: const EdgeInsetsDirectional.only(end: ReevSpacing.s2),
            child: Text(
              label,
              style: typography.base.copyWith(color: colors.foreground),
            ),
          ),
        ),
    ],
  );
}

/// Checkbox: 48dp target, glyph inside (never color only), tri-state.
class ReevCheckbox extends StatelessWidget {
  const ReevCheckbox({
    super.key,
    required this.value,
    required this.onChanged,
    this.label,
  });

  /// true, false, or null (mixed).
  final bool? value;
  final ValueChanged<bool>? onChanged;
  final String? label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final on = value != false;
    final enabled = onChanged != null;
    final box = Container(
      width: 22,
      height: 22,
      decoration: BoxDecoration(
        color: on ? colors.brand : const Color(0x00000000),
        borderRadius: context.shape.mdRadius,
        border: Border.all(
          color: on ? colors.brand : colors.foregroundSubtle,
          width: 1.5,
        ),
      ),
      child: on
          ? Icon(
              value == null ? Icons.remove : Icons.check,
              size: 16,
              color: colors.primaryForeground,
            )
          : null,
    );
    return Semantics(
      checked: value == true,
      mixed: value == null,
      enabled: enabled,
      label: label,
      child: Opacity(
        opacity: enabled ? 1 : 0.5,
        child: InkWell(
          borderRadius: context.shape.lgRadius,
          onTap: enabled ? () => onChanged!(value != true) : null,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
              minWidth: ReevSpacing.minTouchTarget,
            ),
            child: _labelled(
              context,
              Padding(padding: const EdgeInsetsDirectional.all(13), child: box),
              label,
            ),
          ),
        ),
      ),
    );
  }
}

/// Radio. Group state lives with the caller (value/groupValue).
class ReevRadio<T> extends StatelessWidget {
  const ReevRadio({
    super.key,
    required this.value,
    required this.groupValue,
    required this.onChanged,
    this.label,
  });

  final T value;
  final T? groupValue;
  final ValueChanged<T>? onChanged;
  final String? label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final selected = value == groupValue;
    final enabled = onChanged != null;
    final dot = Container(
      width: 22,
      height: 22,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        border: Border.all(
          color: selected ? colors.brand : colors.foregroundSubtle,
          width: 1.5,
        ),
      ),
      child: selected
          ? Container(
              width: 10,
              height: 10,
              decoration: BoxDecoration(
                color: colors.brand,
                shape: BoxShape.circle,
              ),
            )
          : null,
    );
    return Semantics(
      inMutuallyExclusiveGroup: true,
      checked: selected,
      enabled: enabled,
      label: label,
      child: Opacity(
        opacity: enabled ? 1 : 0.5,
        child: InkWell(
          borderRadius: context.shape.lgRadius,
          onTap: enabled ? () => onChanged!(value) : null,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
              minWidth: ReevSpacing.minTouchTarget,
            ),
            child: _labelled(
              context,
              Padding(padding: const EdgeInsetsDirectional.all(13), child: dot),
              label,
            ),
          ),
        ),
      ),
    );
  }
}

class ReevSegment<T> {
  const ReevSegment({required this.value, required this.label, this.icon});
  final T value;
  final String label;
  final IconData? icon;
}

/// Segmented control: FakeGlass track, selected segment has a check/glyph
/// and bold weight (not color only). Segments wrap their text; they never
/// truncate at large text scales (the row scrolls horizontally instead).
class ReevSegmented<T> extends StatelessWidget {
  const ReevSegmented({
    super.key,
    required this.segments,
    required this.selected,
    required this.onChanged,
  });

  final List<ReevSegment<T>> segments;
  final T selected;
  final ValueChanged<T> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final glass = context.glass;
    final typography = context.typography;
    final motion = context.motion;
    return Container(
      padding: const EdgeInsetsDirectional.all(3),
      decoration: BoxDecoration(
        color: glass.surfaceFill(
          MediaQuery.maybeOf(context)?.highContrast ?? false,
        ),
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: glass.surfaceBorder),
      ),
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final s in segments)
              Semantics(
                button: true,
                selected: s.value == selected,
                label: s.label,
                onTap: () => onChanged(s.value),
                excludeSemantics: true,

                child: InkWell(
                  borderRadius: context.shape.lgRadius,
                  onTap: () => onChanged(s.value),
                  child: AnimatedContainer(
                    duration: motion.effective(motion.fast),
                    constraints: const BoxConstraints(
                      minHeight: ReevSpacing.minTouchTarget - 6,
                    ),
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: ReevSpacing.s3,
                    ),
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: s.value == selected
                          ? colors.selected
                          : const Color(0x00000000),
                      borderRadius: context.shape.lgRadius,
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (s.value == selected)
                          Padding(
                            padding: const EdgeInsetsDirectional.only(
                              end: ReevSpacing.s1,
                            ),
                            child: Icon(
                              Icons.check,
                              size: 16,
                              color: colors.brand,
                            ),
                          )
                        else if (s.icon != null)
                          Padding(
                            padding: const EdgeInsetsDirectional.only(
                              end: ReevSpacing.s1,
                            ),
                            child: Icon(
                              s.icon,
                              size: 16,
                              color: colors.foregroundSubtle,
                            ),
                          ),
                        Text(
                          s.label,
                          style: typography.base.copyWith(
                            color: s.value == selected
                                ? colors.foreground
                                : colors.foregroundSubtle,
                            fontWeight: s.value == selected
                                ? FontWeight.w700
                                : FontWeight.w500,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
