import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import 'common.dart';

/// Port of the reference's ReevPowerSettingsSection, which the reference renders
/// inside General. Its own source gives the shape:
///   - a card: rounded-xl, border, bg-surface, p-4, title text-ui-base medium
///     and subtitle text-ui-sm subtle above the control;
///   - the mode control is NOT a select. It is three buttons that carry a title
///     AND a hint each, in the same rounded-lg bordered box, with the active one
///     taking border-brand plus bg-brand/10 and aria-pressed. The hints are most
///     of what the section is for, so a dropdown would lose them;
///   - the notifications row is full width, bordered, px-3 py-2, title
///     text-ui-sm medium with a text-ui-xs subtle hint on the left and a plain
///     size-4 checkbox on the right - a checkbox, not a switch;
///   - defaults are balanced and notifications on, from both readLocal
///     fallbacks in the reference.
class PowerSection extends StatefulWidget {
  const PowerSection({super.key, required this.scope});
  final SectionScope scope;

  @override
  State<PowerSection> createState() => _PowerSectionState();
}

class _PowerSectionState extends State<PowerSection> {
  /// The hub's answer. Null means "not confirmed yet", and the card renders
  /// nothing in that state: the reference hides the whole section when its
  /// native side cannot take the setting, and a mode button that changes only a
  /// local enum would be exactly the dead control we must not ship.
  PowerSettingsEcho? _echo;
  bool _asked = false;

  PowerSettingsWire? get _wire => widget.scope.env.powerWire;

  @override
  void initState() {
    super.initState();
    _push(widget.scope.c.powerMode, widget.scope.c.powerTurnNotifications);
  }

  Future<void> _push(PowerMode mode, bool notif) async {
    final wire = _wire;
    if (wire == null) return;
    final echo = await wire(mode, notif);
    if (!mounted) return;
    setState(() {
      _asked = true;
      _echo = echo;
    });
    // The hub's values win over the local ones, including when it corrected an
    // unknown mode back to balanced.
    if (echo != null) {
      widget.scope.c.update((s) {
        s.powerMode = echo.mode;
        s.powerTurnNotifications = echo.turnNotifications;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_wire == null || (_asked && _echo == null)) return const SizedBox.shrink();
    final scope = widget.scope;
    final c = scope.c;
    final l = scope.l;
    final colors = context.colors;
    final t = context.typography;
    final options = <(PowerMode, String, String)>[
      (PowerMode.balanced, l.settingsPowerModeBalanced, l.settingsPowerModeBalancedHint),
      (
        PowerMode.performance,
        l.settingsPowerModePerformance,
        l.settingsPowerModePerformanceHint
      ),
      (PowerMode.saver, l.settingsPowerModeSaver, l.settingsPowerModeSaverHint),
    ];
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: colors.card,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: colors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(l.settingsPowerTitle,
              style: t.base.copyWith(
                  color: colors.foreground, fontWeight: FontWeight.w500)),
          const SizedBox(height: 4),
          Text(l.settingsPowerSubtitle,
              style: t.sm.copyWith(color: colors.foregroundSubtle, height: 1.4)),
          const SizedBox(height: 16),
          // One column on a phone; the reference collapses to one column below md.
          for (final o in options) ...[
            _ModeButton(
              title: o.$2,
              hint: o.$3,
              selected: c.powerMode == o.$1,
              onTap: () {
                c.update((s) => s.powerMode = o.$1);
                _push(o.$1, c.powerTurnNotifications);
              },
            ),
            if (o != options.last) const SizedBox(height: 8),
          ],
          const SizedBox(height: 12),
          _NotificationsRow(
            title: l.settingsPowerTurnNotifications,
            hint: l.settingsPowerTurnNotificationsHint,
            value: c.powerTurnNotifications,
            onChanged: (v) {
              c.update((s) => s.powerTurnNotifications = v);
              _push(c.powerMode, v);
            },
          ),
        ],
      ),
    );
  }
}

class _ModeButton extends StatelessWidget {
  const _ModeButton(
      {required this.title,
      required this.hint,
      required this.selected,
      required this.onTap});
  final String title;
  final String hint;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return Semantics(
      button: true,
      selected: selected,
      label: '$title. $hint',
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(8),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          decoration: BoxDecoration(
            color: selected
                ? colors.brand.withValues(alpha: 0.10)
                : Colors.transparent,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(
                color: selected ? colors.brand : colors.border),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(title,
                  style: t.sm.copyWith(
                      color: colors.foreground, fontWeight: FontWeight.w500)),
              const SizedBox(height: 2),
              Text(hint,
                  style:
                      t.xs.copyWith(color: colors.foregroundSubtle, height: 1.4)),
            ],
          ),
        ),
      ),
    );
  }
}

class _NotificationsRow extends StatelessWidget {
  const _NotificationsRow(
      {required this.title,
      required this.hint,
      required this.value,
      required this.onChanged});
  final String title;
  final String hint;
  final bool value;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final t = context.typography;
    return InkWell(
      onTap: () => onChanged(!value),
      borderRadius: BorderRadius.circular(8),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: colors.border),
        ),
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title,
                      style: t.sm.copyWith(
                          color: colors.foreground,
                          fontWeight: FontWeight.w500)),
                  const SizedBox(height: 2),
                  Text(hint,
                      style: t.xs.copyWith(
                          color: colors.foregroundSubtle, height: 1.4)),
                ],
              ),
            ),
            const SizedBox(width: 12),
            Checkbox(
              value: value,
              onChanged: (v) => onChanged(v ?? false),
              visualDensity: VisualDensity.compact,
              materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
            ),
          ],
        ),
      ),
    );
  }
}
