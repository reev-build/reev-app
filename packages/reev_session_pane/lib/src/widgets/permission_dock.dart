import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/state.dart';

/// Permission prompt docked in the composer slot. Renders the design-system
/// ReevApprovalDock for every prompt: one numbered full-width row per wire
/// option in wire order (Allow / Always allow / Deny), like the reference
/// PermissionDialog, plus a free-text slot when the wire offers one.
/// Mapping: first non-deny option = Allow, second = Always, destructive =
/// Deny, free-text option = the text slot, anything else = extra option.
/// The wire says rejection by kind, not by a destructive flag: `rejectOnce` /
/// `rejectAlways` are the Deny options.
bool _isReject(PermissionOption e) =>
    e.destructive ||
    (e.kind != null && (e.kind!.startsWith('reject') || e.kind == 'deny'));

class PermissionDock extends StatefulWidget {
  const PermissionDock(
      {super.key, required this.prompt, required this.onAnswer});
  final PermissionPrompt prompt;
  final Future<void> Function(String optionId, String? text) onAnswer;
  @override
  State<PermissionDock> createState() => _PermissionDockState();
}

class _PermissionDockState extends State<PermissionDock> {
  /// The row the user picked but has not answered yet. The reference answers
  /// on a second tap of that row or on Confirm, never on the first tap
  /// (PermissionDialog.tsx:1047-1051, :1272-1285): a permission grant is a
  /// decision, and one tap away from any row it can be a mis-tap.
  String? _picked;

  @override
  void didUpdateWidget(PermissionDock old) {
    super.didUpdateWidget(old);
    // A different prompt is a different question; the pick does not carry.
    if (old.prompt.id != widget.prompt.id) _picked = null;
  }

  void _pick(PermissionOption e) {
    if (!e.enabled) return;
    if (_picked == e.id) {
      widget.onAnswer(e.id, null);
      return;
    }
    setState(() => _picked = e.id);
  }

  @override
  Widget build(BuildContext context) {
    final prompt = widget.prompt;
    final onAnswer = widget.onAnswer;
    final s = PaneStrings.of(context);
    final o = prompt.options;
    // A pick that the current prompt no longer offers answers nothing.
    final picked =
        o.any((e) => !e.freeText && e.id == _picked) ? _picked : null;
    final deny = o.where(_isReject).firstOrNull;
    final free = o.where((e) => e.freeText).firstOrNull;
    // Reference (PermissionDialog): one numbered row per option, in wire
    // order - Allow, Always allow, Deny - with the free-text slot below. The
    // engine's own labels are used verbatim; only the kind decides styling,
    // so a rejection is never rendered as an extra grant and there is no
    // phantom "Cancel" in the deny slot.
    final numbered = <ReevApprovalOption>[
      for (final e in o)
        if (!e.freeText)
          ReevApprovalOption(
            label: e.label,
            description: e.description,
            reject: _isReject(e),
            selected: picked == e.id,
            tag: e.elevated ? s.t('notRecommended') : null,
            kind: e.elevated
                ? ReevApprovalOptionKind.elevated
                : ReevApprovalOptionKind.normal,
            onTap: e.enabled ? () => _pick(e) : null,
          ),
    ];
    final risk = switch (prompt.risk) {
      PermissionRisk.low => ReevApprovalRisk.low,
      PermissionRisk.medium => ReevApprovalRisk.medium,
      PermissionRisk.high => ReevApprovalRisk.high,
    };
    final riskLabel = s.t(switch (prompt.risk) {
      PermissionRisk.low => 'riskLow',
      PermissionRisk.medium => 'riskMedium',
      PermissionRisk.high => 'riskHigh',
    });
    return Padding(
      key: const Key('permission-dock'),
      padding: EdgeInsets.fromLTRB(
          10, 4, 10, MediaQuery.paddingOf(context).bottom + 12),
      child: ConstrainedBox(
        constraints:
            BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.62),
        // The reference keeps the option rows and Confirm pinned and scrolls
        // only the content above them (PermissionDialog.tsx:898 max-h with
        // overflow-hidden, options pinned at :965). Wrapping the whole dock in
        // one scroll view put Allow and Deny below the fold on a long command,
        // so the dock pins them and scrolls the block above them instead.
        child: Builder(builder: (ctx) {
          // Pinning only holds when the option rows plus Confirm fit under the
          // cap. The reference switches to a single scroll container on a short
          // viewport ([@media(min-height:36rem)]); a large text scale is the
          // same case, and pinning there overflows instead of scrolling.
          final scale = MediaQuery.textScalerOf(ctx).scale(1);
          final pin = scale <= 1.5;
          final column = Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (prompt.header != null)
                Padding(
                    key: const Key('permission-dock-header'),
                    padding: const EdgeInsets.only(bottom: 8),
                    child: prompt.header),
              _PinSlot(
                pin: pin,
                child: ReevApprovalDock(
                  pinActions: pin,
                  title: prompt.subject,
                  riskLabel: riskLabel,
                  risk: risk,
                  // Reference: the card's subtitle is the awaiting line; each
                  // option carries its own description in its row.
                  description: s.t('awaiting'),
                  command: prompt.command,
                  // Backend may send the engine detail or raw tool input here
                  // (v4_bridge): collapse any newlines so the chip stays one
                  // line; the kit chip ellipsizes overflow.
                  meta: [
                    if (prompt.detail != null)
                      ReevApprovalMeta(
                          prompt.detail!
                              .trim()
                              .replaceAll(RegExp(r'\s*\n+\s*'), ' '),
                          icon: Icons.folder_outlined)
                  ],
                  // Unused while numberedOptions is set; kept for the ctor.
                  allowLabel: s.t('confirm'),
                  denyLabel: deny?.label ?? s.t('cancel'),
                  numberedOptions: numbered,
                  // The reference's Confirm (common.confirm): answers the picked
                  // row. Disabled-looking until something is picked, because it has
                  // nothing to confirm yet.
                  confirmLabel: s.t('confirm'),
                  onConfirm:
                      picked == null ? null : () => onAnswer(picked, null),
                  freeTextHint: free == null ? null : s.t('permFree'),
                  freeTextSendLabel: free == null ? null : s.t('send'),
                  onFreeText: free == null
                      ? null
                      : (text) => onAnswer(free.id, text.trim()),
                ),
              ),
            ],
          );
          return pin ? column : SingleChildScrollView(child: column);
        }),
      ),
    );
  }
}

/// Wraps the dock in a Flexible only when the pinned layout is in use; a
/// Flexible inside an unbounded scroll view would throw.
class _PinSlot extends StatelessWidget {
  const _PinSlot({required this.pin, required this.child});
  final bool pin;
  final Widget child;
  @override
  Widget build(BuildContext context) => pin ? Flexible(child: child) : child;
}
