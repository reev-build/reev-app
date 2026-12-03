// ============================================================
// The settings round's line
// ============================================================
// A "configure" leaves a control round in the transcript without a user
// bubble: its presentation is the new run's card, and this line above the
// card says what changed — the tool line's single-line style: sliders icon,
// "Settings changed", one segment per touched setting, the time, joined by
// "·". It is a record, not a control. Port of zcode
// components/workflow-timeline/WorkflowSettingsChangeRow.tsx.

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../../l10n/strings.dart';
import '../../logic/subagent_model_label.dart';
import '../../logic/workflow_settings_change.dart';
import 'lucide_icons.dart';

/// Adapts PaneStrings to the injected FormatMessage the logic layer asks for.
FormatMessage paneFormatMessage(PaneStrings s) => (id, [values]) =>
    values == null
        ? s.t(id)
        : s.tf(id, {for (final e in values.entries) e.key: '${e.value}'});

class WorkflowSettingsChangeRow extends StatelessWidget {
  const WorkflowSettingsChangeRow({
    super.key,
    required this.amend,
    this.atMs,
    this.providerName,
  });

  final WorkflowSettingsAmendMeta amend;

  /// The round's time (epoch ms); absent = not written.
  final int? atMs;

  /// providerId -> provider name (the same lookup as the card's model
  /// segment); absent falls back to the bare modelId.
  final String? Function(String providerId)? providerName;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final s = PaneStrings.of(context);
    final segments = workflowSettingsChangeSegments(
      amend,
      WorkflowSubagentModelDeps(
        formatMessage: paneFormatMessage(s),
        providerName: providerName,
      ),
    );
    // The original pins hour12: false (interface language, not the
    // system's): write the local HH:mm directly.
    final time = atMs == null
        ? null
        : () {
            final d = DateTime.fromMillisecondsSinceEpoch(atMs!).toLocal();
            return '${d.hour.toString().padLeft(2, '0')}:${d.minute.toString().padLeft(2, '0')}';
          }();
    final parts = <String>[
      s.t('chatToolCallWorkflowSettingsChangeKind'),
      ...segments,
      if (time != null) time,
    ];
    final style = t.base.copyWith(color: c.foregroundSubtle);
    return Padding(
      key: const Key('workflow-settings-change-row'),
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: [
          LucideIcon(LucideGlyph.slidersHorizontal,
              size: 16, color: c.foregroundSubtle),
          const SizedBox(width: 8),
          Expanded(
            child: Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                for (var i = 0; i < parts.length; i++) ...[
                  if (i > 0)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(end: 8),
                      child: Text('·',
                          style: t.base.copyWith(color: c.foregroundSubtlest)),
                    ),
                  Padding(
                    padding: EdgeInsetsDirectional.only(
                        end: i < parts.length - 1 ? 8 : 0),
                    child: Text(
                      parts[i],
                      style: i == 0
                          ? style.copyWith(fontWeight: FontWeight.w500)
                          : time != null && i == parts.length - 1
                              ? style.copyWith(
                                  color: c.foregroundSubtlest,
                                  fontFeatures: const [
                                    FontFeature.tabularFigures()
                                  ],
                                )
                              : style,
                    ),
                  ),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}
