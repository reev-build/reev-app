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
    (e.kind != null &&
        (e.kind!.startsWith('reject') || e.kind == 'deny'));

class PermissionDock extends StatelessWidget {
  const PermissionDock({super.key, required this.prompt, required this.onAnswer});
  final PermissionPrompt prompt;
  final Future<void> Function(String optionId, String? text) onAnswer;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final o = prompt.options;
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
            tag: e.elevated ? s.t('notRecommended') : null,
            kind: e.elevated
                ? ReevApprovalOptionKind.elevated
                : ReevApprovalOptionKind.normal,
            onTap: e.enabled ? () => onAnswer(e.id, null) : null,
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
      padding: EdgeInsets.fromLTRB(10, 4, 10, MediaQuery.paddingOf(context).bottom + 12),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.62),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (prompt.header != null)
                Padding(
                    key: const Key('permission-dock-header'),
                    padding: const EdgeInsets.only(bottom: 8),
                    child: prompt.header),
              ReevApprovalDock(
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
            meta: [if (prompt.detail != null) ReevApprovalMeta(prompt.detail!.trim().replaceAll(RegExp(r'\s*\n+\s*'), ' '), icon: Icons.folder_outlined)],
            // Unused while numberedOptions is set; kept for the ctor.
            allowLabel: s.t('confirm'),
            denyLabel: deny?.label ?? s.t('cancel'),
            numberedOptions: numbered,
            freeTextHint: free == null ? null : s.t('permFree'),
            freeTextSendLabel: free == null ? null : s.t('send'),
            onFreeText: free == null ? null : (text) => onAnswer(free.id, text.trim()),
          ),
            ],
          ),
        ),
      ),
    );
  }
}
