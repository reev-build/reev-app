import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../model/state.dart';

/// Access-mode dropdown (user ruling 7:34, reference: mode-menu shot): a
/// SMALL popup anchored to the access button, opening above it. One rounded
/// surface, plain compact rows (icon + title + description, subtle check on
/// the selected row) - no pill bars, no modal sheet. Order matches the
/// reference: Plan, Ask before changes, Autonomous, 2P, Full access.
///
/// Lucide -> Material icon approximations: lightbulb -> lightbulb_outline,
/// hand -> back_hand_outlined, shield-check -> verified_user_outlined,
/// database (2P) -> storage_outlined, shield -> shield_outlined.
class AccessModeDropdown extends StatelessWidget {
  const AccessModeDropdown({
    super.key,
    required this.current,
    required this.onSelected,
    required this.child,
    this.tooltip,
    this.enabled = true,
  });
  final ApprovalMode current;
  final ValueChanged<ApprovalMode> onSelected;

  /// The anchor visual. Taps are handled by the popup; the child should not
  /// be a button itself.
  final Widget child;
  final String? tooltip;

  /// When false, the child renders without the popup.
  final bool enabled;

  static IconData iconOf(ApprovalMode m) => switch (m) {
        ApprovalMode.plan => Icons.lightbulb_outline,
        ApprovalMode.normal => Icons.back_hand_outlined,
        ApprovalMode.guarded => Icons.verified_user_outlined,
        ApprovalMode.twop => Icons.storage_outlined,
        ApprovalMode.yolo => Icons.shield_outlined,
      };

  @override
  Widget build(BuildContext context) {
    if (!enabled) return child;
    return PopupMenuButton<ApprovalMode>(
      tooltip: tooltip,
      onSelected: onSelected,
      color: const Color(0x00000000),
      elevation: 0,
      padding: EdgeInsets.zero,
      constraints: const BoxConstraints(minWidth: 240, maxWidth: 280),
      itemBuilder: (_) => [_AccessModeEntry(current: current)],
      child: child,
    );
  }
}

/// The reference trigger: hand icon on a small rounded square, 48px hit (Android a11y minimum).
class AccessModeTrigger extends StatelessWidget {
  const AccessModeTrigger({super.key, this.semanticLabel, this.shieldColor});
  final String? semanticLabel;

  /// Optional restyle (null = the default hand icon on a rounded square):
  /// an outlined alert-shield in this colour, no square (old app).
  final Color? shieldColor;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    if (shieldColor != null) {
      return Semantics(
        button: true,
        label: semanticLabel,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: CustomPaint(
                size: const Size(18, 18), painter: _ShieldAlertPainter(shieldColor!)),
          ),
        ),
      );
    }
    return Semantics(
      button: true,
      label: semanticLabel,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
        child: Center(
          widthFactor: 1,
          heightFactor: 1,
          child: Container(
            width: 36,
            height: 36,
            decoration: BoxDecoration(
              color: colors.surface,
              borderRadius: context.shape.mdRadius,
            ),
            child: Icon(Icons.back_hand_outlined,
                size: 20, color: colors.foregroundSubtle),
          ),
        ),
      ),
    );
  }
}

/// Outlined shield with an exclamation mark (24 grid, 1.7 stroke).
class _ShieldAlertPainter extends CustomPainter {
  _ShieldAlertPainter(this.color);
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.7
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final path = Path()
      ..moveTo(12, 2.8)
      ..cubicTo(14.2, 4.7, 17, 5.6, 19, 5.6)
      ..lineTo(20, 6.4)
      ..lineTo(20, 13)
      ..cubicTo(20, 18, 16.4, 20.5, 12.3, 21.9)
      ..lineTo(11.7, 21.9)
      ..cubicTo(7.6, 20.5, 4, 18, 4, 13)
      ..lineTo(4, 6.4)
      ..lineTo(5, 5.6)
      ..cubicTo(7, 5.6, 9.8, 4.7, 12, 2.8)
      ..close()
      ..moveTo(12, 8.5)
      ..lineTo(12, 12.5)
      ..moveTo(12, 16.2)
      ..lineTo(12.01, 16.2);
    canvas.drawPath(path, p);
  }

  @override
  bool shouldRepaint(_ShieldAlertPainter o) => o.color != color;
}

class _AccessModeEntry extends PopupMenuEntry<ApprovalMode> {
  const _AccessModeEntry({required this.current});
  final ApprovalMode current;

  static const double rowHeight = 52;

  @override
  double get height => ApprovalMode.values.length * rowHeight + 13;

  @override
  bool represents(ApprovalMode? value) => value == current;

  @override
  State<_AccessModeEntry> createState() => _AccessModeEntryState();
}

class _AccessModeEntryState extends State<_AccessModeEntry> {
  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final type = context.typography;
    String title(ApprovalMode m) => switch (m) {
          ApprovalMode.normal => s.t('default'),
          ApprovalMode.guarded => s.t('guarded'),
          ApprovalMode.plan => s.t('plan'),
          ApprovalMode.twop => s.t('twop'),
          ApprovalMode.yolo => s.t('yolo'),
        };
    String desc(ApprovalMode m) => switch (m) {
          ApprovalMode.normal => s.t('dDefault'),
          ApprovalMode.guarded => s.t('dGuarded'),
          ApprovalMode.plan => s.t('dPlan'),
          ApprovalMode.twop => s.t('dTwop'),
          ApprovalMode.yolo => s.t('dYolo'),
        };
    return Padding(
      padding: const EdgeInsets.all(6),
      child: Container(
        decoration: BoxDecoration(
          color: colors.popover,
          borderRadius: context.shape.xlRadius,
          border: Border.all(color: colors.popoverBorder),
        ),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          for (final m in ApprovalMode.values) ...[
            // Reference mode menu: divider after the first option (Plan).
            if (m == ApprovalMode.values[1])
              Divider(height: 1, thickness: 1, color: colors.popoverBorder),
            InkWell(
              key: Key('access-option-${m.name}'),
              onTap: () => Navigator.pop(context, m),
              child: ConstrainedBox(
                constraints:
                    const BoxConstraints(minHeight: _AccessModeEntry.rowHeight),
                child: Padding(
                  padding:
                      const EdgeInsetsDirectional.fromSTEB(12, 6, 12, 6),
                  child: Row(children: [
                    Icon(AccessModeDropdown.iconOf(m),
                        size: 22, color: colors.foregroundSubtle),
                    const SizedBox(width: ReevSpacing.s2),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          BidiText(title(m),
                              style: type.base.copyWith(
                                  color: colors.foreground,
                                  fontWeight: FontWeight.w500)),
                          BidiText(desc(m),
                              style: type.caption
                                  .copyWith(color: colors.foregroundSubtle)),
                        ],
                      ),
                    ),
                    if (m == widget.current)
                      Icon(Icons.check,
                          size: 18, color: colors.foregroundSubtle),
                  ]),
                ),
              ),
            ),
          ],
        ]),
      ),
    );
  }
}
