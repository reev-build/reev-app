import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/state.dart';

/// Permission prompt docked in the composer slot. Renders the design-system
/// ReevApprovalDock for every prompt: Deny / Allow (and Always) on one row,
/// further options (Full access is elevated) as tiles, and a free-text slot.
/// Mapping: first non-deny option = Allow, second = Always, destructive =
/// Deny, free-text option = the text slot, anything else = extra option.
class PermissionDock extends StatelessWidget {
  const PermissionDock({super.key, required this.prompt, required this.onAnswer});
  final PermissionPrompt prompt;
  final Future<void> Function(String optionId, String? text) onAnswer;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final o = prompt.options;
    final deny = o.where((e) => e.destructive).firstOrNull;
    final free = o.where((e) => e.freeText).firstOrNull;
    final rest = o.where((e) => !e.destructive && !e.freeText && !e.elevated).toList();
    final elevated = o.where((e) => e.elevated).toList();
    final allow = rest.isNotEmpty ? rest[0] : null;
    final always = rest.length > 1 ? rest[1] : null;
    final extras = [...rest.skip(2), ...elevated];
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
            description: allow?.description ?? s.t('awaiting'),
            command: prompt.command,
            // Backend may send the engine detail or raw tool input here
            // (v4_bridge): collapse any newlines so the chip stays one
            // line; the kit chip ellipsizes overflow.
            meta: [if (prompt.detail != null) ReevApprovalMeta(prompt.detail!.trim().replaceAll(RegExp(r'\s*\n+\s*'), ' '), icon: Icons.folder_outlined)],
            allowLabel: allow?.label ?? s.t('confirm'),
            denyLabel: deny?.label ?? s.t('cancel'),
            alwaysLabel: always?.label,
            onAllow: allow == null || !allow.enabled ? null : () => onAnswer(allow.id, null),
            onDeny: deny == null ? null : () => onAnswer(deny.id, null),
            onAlways: always == null || !always.enabled ? null : () => onAnswer(always.id, null),
            extraOptions: [
              for (final e in extras)
                ReevApprovalOption(
                  label: e.label,
                  description: e.description,
                  tag: e.elevated ? s.t('notRecommended') : null,
                  icon: e.elevated ? Icons.gpp_maybe_outlined : null,
                  kind: e.elevated ? ReevApprovalOptionKind.elevated : ReevApprovalOptionKind.normal,
                  onTap: e.enabled ? () => onAnswer(e.id, null) : null,
                ),
            ],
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
