import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../tokens/reev_spacing.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_legible.dart';
import 'reev_badge.dart';
import 'reev_button.dart';

/// Quota banner and model picker states. Spec: docs/SPEC_QUOTA.md.

enum ReevQuotaLevel { ok, warn, critical, exhausted }

/// Slim banner above the composer when quota runs low. Levels: warn (75%),
/// critical (90%), exhausted (100%). Never color alone: icon + text at every
/// level. The action is a compact 44-hit-area button; critical pulses once
/// per appearance (static under reduced motion).
class ReevQuotaBanner extends StatefulWidget {
  const ReevQuotaBanner({
    super.key,
    required this.level,
    required this.label,
    this.actionLabel,
    this.onAction,
    this.resetLabel,
  });

  final ReevQuotaLevel level;

  /// Full spoken label ("90% of daily quota used"), localized by caller.
  final String label;
  final String? actionLabel;
  final VoidCallback? onAction;

  /// When the quota resets ("resets in 3h"), shown after the label.
  final String? resetLabel;

  @override
  State<ReevQuotaBanner> createState() => _ReevQuotaBannerState();
}

class _ReevQuotaBannerState extends State<ReevQuotaBanner>
    with SingleTickerProviderStateMixin {
  late final AnimationController _pulse;

  @override
  void initState() {
    super.initState();
    _pulse = AnimationController(vsync: this, duration: ReevMotion.pulseD * 2);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (widget.level == ReevQuotaLevel.critical &&
        !context.motion.reduceMotion &&
        !_pulse.isAnimating &&
        !_pulse.isCompleted) {
      _pulse.forward();
    }
  }

  @override
  void dispose() {
    _pulse.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final (icon, tint) = switch (widget.level) {
      ReevQuotaLevel.ok => (Icons.battery_std_outlined, colors.success),
      ReevQuotaLevel.warn => (Icons.battery_4_bar_outlined, colors.warning),
      ReevQuotaLevel.critical => (
        Icons.battery_2_bar_outlined,
        colors.destructive,
      ),
      ReevQuotaLevel.exhausted => (
        Icons.battery_0_bar_outlined,
        colors.destructive,
      ),
    };
    return AnimatedBuilder(
      animation: _pulse,
      builder: (context, _) {
        final boost =
            widget.level == ReevQuotaLevel.critical &&
                !context.motion.reduceMotion
            ? 0.08 * (0.5 * (1 - (2 * _pulse.value - 1).abs()))
            : 0.0;
        return Semantics(
          container: true,
          liveRegion:
              widget.level == ReevQuotaLevel.critical ||
              widget.level == ReevQuotaLevel.exhausted,
          child: Container(
            width: double.infinity,
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s4,
              vertical: ReevSpacing.s2,
            ),
            color: tint.withValues(alpha: 0.10 + boost),
            child: Row(
              children: [
                // The light-theme warning tint is only about 2.5:1 on its own
                // 10% fill; correct the icon to WCAG non-text 3:1.
                Icon(
                  icon,
                  size: 16,
                  color: reevLegibleOn(
                    tint,
                    Color.lerp(colors.background, tint, 0.10 + boost)!,
                    colors.foreground,
                    min: 3.0,
                  ),
                ),
                const SizedBox(width: ReevSpacing.s2),
                Expanded(
                  child: Text(
                    widget.resetLabel == null
                        ? widget.label
                        : '${widget.label} - ${widget.resetLabel}',
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: typography.caption.copyWith(
                      color: colors.foreground,
                    ),
                  ),
                ),
                if (widget.actionLabel != null)
                  ReevButton(
                    label: widget.actionLabel!,
                    variant: ReevButtonVariant.ghost,
                    size: ReevButtonSize.compact,
                    onPressed: widget.onAction,
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Picker state of one model.
enum ReevModelState {
  /// Selectable.
  available,

  /// The currently selected model (check mark, accent).
  current,

  /// Not on this plan / over quota: shown disabled with a reason badge.
  restricted,
}

/// One model in the picker.
class ReevModelOption {
  const ReevModelOption({
    required this.id,
    required this.name,
    this.detail = '',
    this.state = ReevModelState.available,
    this.reasonLabel = '',
  });
  final String id;
  final String name;

  /// Provider or speed note ("fast", "reasoning"), localized by caller.
  final String detail;
  final ReevModelState state;

  /// Why restricted ("Plan", "Quota"); shown as a badge, never color alone.
  final String reasonLabel;
}

/// Model picker list: current carries a check at the end edge, restricted
/// rows are dimmed, disabled and badged. Rows min 44.
class ReevModelPickerList extends StatelessWidget {
  const ReevModelPickerList({super.key, required this.models, this.onSelect});

  final List<ReevModelOption> models;
  final ValueChanged<String>? onSelect;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      children: [
        for (var i = 0; i < models.length; i++) ...[
          if (i > 0) Divider(height: 1, color: colors.border),
          Builder(
            builder: (context) {
              final m = models[i];
              final restricted = m.state == ReevModelState.restricted;
              final current = m.state == ReevModelState.current;
              return Semantics(
                button: true,
                selected: current,
                enabled: !restricted,
                excludeSemantics: true,
                label: [
                  m.name,
                  if (m.detail.isNotEmpty) m.detail,
                  if (restricted && m.reasonLabel.isNotEmpty) m.reasonLabel,
                ].join('. '),
                onTap: restricted || onSelect == null
                    ? null
                    : () => onSelect!(m.id),
                child: InkWell(
                  onTap: restricted || onSelect == null
                      ? null
                      : () => onSelect!(m.id),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(
                      minHeight: ReevSpacing.minTouchTarget,
                    ),
                    child: Padding(
                      padding: const EdgeInsetsDirectional.symmetric(
                        vertical: ReevSpacing.s2,
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  m.name,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: typography.base.copyWith(
                                    fontWeight: current
                                        ? FontWeight.w600
                                        : FontWeight.w400,
                                    color: restricted
                                        ? reevLegibleText(
                                            colors.foregroundSubtlest,
                                            colors.background,
                                            colors.foreground,
                                          )
                                        : colors.foreground,
                                  ),
                                ),
                                if (m.detail.isNotEmpty)
                                  Text(
                                    m.detail,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: typography.xs.copyWith(
                                      color: reevLegibleText(
                                        colors.foregroundSubtlest,
                                        colors.background,
                                        colors.foreground,
                                      ),
                                    ),
                                  ),
                              ],
                            ),
                          ),
                          if (restricted && m.reasonLabel.isNotEmpty)
                            ReevBadge(
                              status: ReevBadgeStatus.warning,
                              label: m.reasonLabel,
                            ),
                          if (current)
                            // zaiLight accent is a fill (#EBF4FF), invisible as an
                            // icon on the page (1.05:1); primary reads in both
                            // themes.
                            Icon(
                              Icons.check_rounded,
                              size: 18,
                              color: colors.primary,
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ],
      ],
    );
  }
}
