import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../model/state.dart';

/// Access-mode card (reference: screen recording of the old app, plan menu
/// open at t=122.6-125.5s, frame 382x850 px measured on a 360pt-wide screen,
/// 1 video px = 0.94pt, all values +-1pt).
///
/// Idiom: a FLOATING CARD anchored above the access button, appearing in
/// under 300ms over a 55% black scrim (rgba(0,0,0,0.55)). The conversation
/// stays put behind the scrim; this is NOT a slide-up bottom sheet and has
/// no rounded-top sheet chrome. Tapping outside dismisses.
///
/// Card geometry (measured): width 255.4pt, corner radius 7.5pt, background
/// #101010, no border, vertical padding 11.3pt. Five rows keyed by
/// [ApprovalMode], display order plan, normal (Ask before changes), guarded
/// (Autonomous), yolo (Full access), twop (2P, last). Row pitch 59.1pt,
/// horizontal padding 11.3pt, leading icon 18.8pt at +2.8pt top offset,
/// text block 7.5pt right of the icon, title 14.1pt w600 #C8C8C8,
/// subtitle 11.8pt #7E7E7E, check 15pt #7A7A7A on the selected row.
/// The last row's subtitle wraps to two lines, so that row grows.
///
/// Labels and subtitles are product copy resolved from [PaneStrings] keyed
/// by the [ApprovalMode] in state; no mode name is hard-coded here. The
/// selected row reads from `current`, so a configured mode (e.g. 2P) shows
/// its real name.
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
    this.twopAvailable = true,
  });
  final ApprovalMode current;

  /// 2P (remote database) is offered only while the hub says it is usable
  /// (db-profile availability.available). The row stays when 2P is already
  /// the current mode so the selection is never invisible.
  final bool twopAvailable;
  final ValueChanged<ApprovalMode> onSelected;

  /// The anchor visual. Taps are handled by the dropdown; the child should
  /// not be a button itself.
  final Widget child;
  final String? tooltip;

  /// When false, the child renders without the dropdown behavior.
  final bool enabled;

  /// Card width measured from the reference recording (255.4pt).
  static const double cardWidth = 255.4;

  static IconData iconOf(ApprovalMode m) => switch (m) {
        ApprovalMode.plan => Icons.lightbulb_outline,
        ApprovalMode.normal => Icons.back_hand_outlined,
        ApprovalMode.guarded => Icons.verified_user_outlined,
        ApprovalMode.twop => Icons.storage_outlined,
        ApprovalMode.yolo => Icons.shield_outlined,
      };

  /// Display order from the reference recording: 2P last. Keyed by
  /// [ApprovalMode], never by index, so call-site state cannot land on the
  /// wrong mode.
  static const List<ApprovalMode> displayOrder = [
    ApprovalMode.plan,
    ApprovalMode.normal,
    ApprovalMode.guarded,
    ApprovalMode.yolo,
    ApprovalMode.twop,
  ];

  Future<void> _open(BuildContext context) async {
    final box = context.findRenderObject()! as RenderBox;
    final overlay = Navigator.of(context, rootNavigator: true)
        .context
        .findRenderObject()! as RenderBox;
    final anchor = Rect.fromPoints(
      box.localToGlobal(Offset.zero, ancestor: overlay),
      box.localToGlobal(box.size.bottomRight(Offset.zero), ancestor: overlay),
    );
    final screen = overlay.size;
    final selected = await showGeneralDialog<ApprovalMode>(
      context: context,
      barrierDismissible: true,
      barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
      // Measured scrim: 55% black over the whole conversation.
      barrierColor: const Color(0x8C000000),
      // Measured appear: no ramp; the card is fully open within one
      // video frame (<=34ms at 29.2fps). No slide, no scale.
      transitionDuration: const Duration(milliseconds: 35),
      pageBuilder: (dialogContext, _, __) {
        // Card sits flush above the anchor, left edge aligned to the
        // anchor's left edge, clamped on screen (approximation: the
        // recording's card left edge is within a few pt of the button's
        // left edge; exact anchor offset is inside the +-1pt noise).
        final left = anchor.left.clamp(7.5, screen.width - cardWidth - 7.5);
        final bottom = screen.height - anchor.top;
        return SafeArea(
          child: Padding(
            padding: const EdgeInsets.only(bottom: 3.8),
            child: CustomSingleChildLayout(
              delegate: _CardLayoutDelegate(left: left, bottom: bottom),
              child: AccessModeCard(
                current: current,
                twopAvailable: twopAvailable,
                onSelected: (m) => Navigator.of(dialogContext).pop(m),
              ),
            ),
          ),
        );
      },
    );
    if (selected == null) return;
    // Reference useConfirmDialog.ts:29-48: entering full access from any other
    // mode is confirmed first; picking it while it is already on, and leaving
    // it, apply at once.
    if (selected == ApprovalMode.yolo && current != ApprovalMode.yolo) {
      if (!context.mounted) return;
      if (!await showFullAccessConfirm(context)) return;
    }
    onSelected(selected);
  }

  @override
  Widget build(BuildContext context) {
    if (!enabled) return child;
    Widget anchor = Semantics(
      button: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => _open(context),
        child: child,
      ),
    );
    if (tooltip != null) anchor = Tooltip(message: tooltip!, child: anchor);
    return anchor;
  }
}

/// Full access is a mode with no approval step, so turning it on is confirmed
/// in the reference's own shape (ConfirmDialog.tsx:135-211): a destructive
/// dialog whose focus starts on Cancel and whose confirm stays disabled until
/// the user ticks the acknowledgement.
Future<bool> showFullAccessConfirm(BuildContext context) async {
  final s = PaneStrings.of(context);
  final ok = await showReevDialog<bool>(
    context: context,
    builder: (_) => _FullAccessDialog(
      title: s.t('yoloConfirmTitle'),
      body: s.t('yoloConfirmBody'),
      ackLabel: s.t('yoloConfirmAck'),
      confirmLabel: s.t('yoloConfirmCta'),
      cancelLabel: s.t('cancel'),
    ),
  );
  return ok == true;
}

class _FullAccessDialog extends StatefulWidget {
  const _FullAccessDialog({
    required this.title,
    required this.body,
    required this.ackLabel,
    required this.confirmLabel,
    required this.cancelLabel,
  });
  final String title;
  final String body;
  final String ackLabel;
  final String confirmLabel;
  final String cancelLabel;
  @override
  State<_FullAccessDialog> createState() => _FullAccessDialogState();
}

class _FullAccessDialogState extends State<_FullAccessDialog> {
  bool _ack = false;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return ReevDialog(
      semanticLabel: widget.title,
      title: Text(widget.title, style: context.typography.lg),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(widget.body,
              style: context.typography.base
                  .copyWith(color: colors.foregroundSubtle)),
          const SizedBox(height: ReevSpacing.s3),
          InkWell(
            key: const Key('yolo-confirm-ack-row'),
            onTap: () => setState(() => _ack = !_ack),
            child: Row(children: [
              Checkbox(
                key: const Key('yolo-confirm-ack'),
                value: _ack,
                onChanged: (v) => setState(() => _ack = v ?? false),
              ),
              Expanded(
                child: Text(widget.ackLabel, style: context.typography.base),
              ),
            ]),
          ),
        ],
      ),
      actions: [
        ReevButton(
          label: widget.cancelLabel,
          variant: ReevButtonVariant.ghost,
          autofocus: true,
          onPressed: () => Navigator.of(context).pop(false),
        ),
        ReevButton(
          key: const Key('yolo-confirm-cta'),
          label: widget.confirmLabel,
          variant: ReevButtonVariant.destructive,
          onPressed: _ack ? () => Navigator.of(context).pop(true) : null,
        ),
      ],
    );
  }
}

class _CardLayoutDelegate extends SingleChildLayoutDelegate {
  const _CardLayoutDelegate({required this.left, required this.bottom});
  final double left;
  final double bottom;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      const BoxConstraints(maxWidth: AccessModeDropdown.cardWidth);

  @override
  Offset getPositionForChild(Size size, Size childSize) => Offset(
        left,
        size.height - bottom - childSize.height,
      );

  @override
  bool shouldRelayout(_CardLayoutDelegate oldDelegate) =>
      oldDelegate.left != left || oldDelegate.bottom != bottom;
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
                size: const Size(18, 18),
                painter: _ShieldAlertPainter(shieldColor!)),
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

/// The measured card itself, also used directly by golden tests.
class AccessModeCard extends StatelessWidget {
  const AccessModeCard({
    super.key,
    required this.current,
    this.onSelected,
    this.twopAvailable = true,
  });
  final ApprovalMode current;
  final bool twopAvailable;
  final ValueChanged<ApprovalMode>? onSelected;

  // Measured from the reference recording (+-1pt).
  static const Color _cardColor = Color(0xFF101010);
  static const Color _titleColor = Color(0xFFC8C8C8);
  static const Color _subtitleColor = Color(0xFF7E7E7E);
  static const Color _checkColor = Color(0xFF7A7A7A);

  /// Measured divider after the first row (Plan), full-bleed, ~#1A1A1A.
  static const Color _dividerColor = Color(0xFF1A1A1A);

  static const double _radius = 7.5;
  static const double _vPad = 11.3;
  static const double _hPad = 11.3;
  static const double _rowPitch = 59.1;
  static const double _iconSize = 18.8;
  static const double _iconTop = 2.8;
  static const double _textGap = 7.5;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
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
    return Material(
      color: _cardColor,
      borderRadius: BorderRadius.circular(_radius),
      clipBehavior: Clip.antiAlias,
      child: ConstrainedBox(
        constraints:
            const BoxConstraints(maxWidth: AccessModeDropdown.cardWidth),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: _vPad),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            for (final m in AccessModeDropdown.displayOrder) ...[
              if (m != ApprovalMode.twop || twopAvailable || current == m) ...[
                if (m == AccessModeDropdown.displayOrder[1])
                  const Divider(height: 1, thickness: 1, color: _dividerColor),
                InkWell(
                  key: Key('access-option-${m.name}'),
                  onTap: onSelected == null ? null : () => onSelected!(m),
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: _rowPitch),
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: _hPad),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Padding(
                            padding: const EdgeInsets.only(top: _iconTop),
                            child: Icon(AccessModeDropdown.iconOf(m),
                                size: _iconSize, color: _titleColor),
                          ),
                          const SizedBox(width: _textGap),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                BidiText(title(m),
                                    style: const TextStyle(
                                        fontSize: 14.1,
                                        fontWeight: FontWeight.w600,
                                        color: _titleColor,
                                        height: 1.35)),
                                const SizedBox(height: 2),
                                BidiText(desc(m),
                                    style: const TextStyle(
                                        fontSize: 11.8,
                                        color: _subtitleColor,
                                        height: 1.5)),
                              ],
                            ),
                          ),
                          if (m == current)
                            const Padding(
                              padding: EdgeInsets.only(top: 4),
                              child: Icon(Icons.check,
                                  size: 15, color: _checkColor),
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            ],
          ]),
        ),
      ),
    );
  }
}
