import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import 'parts.dart';

/// Component groups of one plugin, drawn the way the reference draws them
/// (PluginComponentGroups.tsx): a kind badge, the host's count, then each component's mono name and its
/// optional description.
///
/// Shared on purpose: the reference renders this same widget in the installed detail and in the
/// marketplace detail, so a second copy here would be the two-resolvers defect in UI form.
///
/// Only the groups it is given are drawn. A kind the plugin does not ship is absent from the list
/// rather than present with a zero count, and the mapper drops a group whose items are empty, which is
/// the reference's own rule - so nothing here has to choose between "none" and "not reported".
class PluginComponentGroups extends StatelessWidget {
  const PluginComponentGroups({super.key, required this.groups});
  final List<PluginComponentGroup> groups;

  /// Kind -> label, from the reference's COMPONENT_LABEL_IDS map. A kind the host grows that we have
  /// no label for keeps the host's own word rather than being folded into a neighbouring kind.
  String _label(ReevL10n l, String kind) => switch (kind) {
        'agent' => l.settingsPluginsDetailComponentAgent,
        'command' => l.settingsPluginsDetailComponentCommand,
        'skill' => l.settingsPluginsDetailComponentSkill,
        'hook' => l.settingsPluginsDetailComponentHook,
        'mcp' => l.settingsPluginsDetailComponentMcp,
        'lsp' => l.settingsPluginsDetailComponentLsp,
        'unknown' => l.settingsPluginsDetailComponentUnknown,
        _ => kind,
      };

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final g in groups) ...[
          Row(
            children: [
              SettingsBadge(_label(l, g.kind)),
              const SizedBox(width: 8),
              Text(
                l.settingsPluginsDetailItems(g.count),
                style: t.xs.copyWith(color: c.foregroundSubtle),
              ),
            ],
          ),
          const SizedBox(height: 6),
          for (final it in g.items)
            Container(
              margin: const EdgeInsets.only(bottom: 4),
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
              decoration: BoxDecoration(
                color: c.surface,
                borderRadius: BorderRadius.circular(6),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    it.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.monoBase.copyWith(
                      fontSize: t.xs.fontSize,
                      color: c.foreground,
                    ),
                  ),
                  if (it.description != null) ...[
                    const SizedBox(height: 2),
                    Text(
                      it.description!,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: t.xs.copyWith(color: c.foregroundSubtle),
                    ),
                  ],
                ],
              ),
            ),
          const SizedBox(height: 10),
        ],
      ],
    );
  }
}
