import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Withheld MCP tools (rug-pull defense, reev-extensions pinning.rs): a
/// server whose tools are new or whose hashes changed has them withheld
/// from the model until approved. The zcode reference has no pinning UI,
/// so this surface is ours at the sheets' standard:
///
/// - One amber warning card above the server list: "N tools waiting for
///   approval", a plain-language line, then per-server groups with
///   per-tool rows (name, New/Changed badge, 1-line description).
/// - Approve per server (every pending tool) and per tool; approving
///   calls host/mcp-pins/approveLive, which writes the pin AND registers
///   the released tools into the live runtime registry.
/// - Dismiss hides the card for the session; it reappears on the next
///   pending-list change (a new withheld tool is never silently hidden).
///
/// Judgment calls (flagged to parent): dismiss is session-local (the
/// backend default is "staying withheld", so rejecting needs no command);
/// per-tool approve button sits on the tool row rather than behind a
/// menu; the card sorts servers alphabetically.
class McpPendingPinsCard extends StatefulWidget {
  const McpPendingPinsCard({super.key, required this.scope});
  final SectionScope scope;

  @override
  State<McpPendingPinsCard> createState() => _McpPendingPinsCardState();
}

class _McpPendingPinsCardState extends State<McpPendingPinsCard> {
  bool _busy = false;
  String? _error;
  String? _dismissedFor;

  SettingsController get _c => widget.scope.c;

  String _signature(List<McpPendingPinItem> items) =>
      items.map((i) => '${i.server}/${i.tool}:${i.status}').join('|');

  Future<void> _approve(String server, List<String>? names) async {
    final hook = _c.onMcpPinApprove;
    if (hook == null || _busy) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    final err = await hook(server, names);
    if (!mounted) return;
    if (err != null) {
      setState(() {
        _busy = false;
        _error = err;
      });
      return;
    }
    _c.update((s) {
      s.mcpPendingPins = [
        for (final i in s.mcpPendingPins)
          if (!(i.server == server &&
              (names == null || names.contains(i.tool))))
            i,
      ];
    });
    setState(() => _busy = false);
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final items = _c.mcpPendingPins;
    if (items.isEmpty) return const SizedBox.shrink();
    if (_dismissedFor == _signature(items)) return const SizedBox.shrink();

    final byServer = <String, List<McpPendingPinItem>>{};
    for (final i in items) {
      byServer.putIfAbsent(i.server, () => []).add(i);
    }
    final servers = byServer.keys.toList()..sort();

    return SettingsGroupCard(
      children: [
        Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  Icon(Icons.warning_amber_rounded,
                      size: 18, color: c.warning),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      l.settingsMcpPinsPendingTitle(items.length),
                      style: t.base.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  IconButton(
                    tooltip: l.settingsMcpPinsDismiss,
                    icon: Icon(Icons.close,
                        size: 18, color: c.foregroundSubtle),
                    onPressed: () => setState(
                        () => _dismissedFor = _signature(items)),
                  ),
                ],
              ),
              Text(
                l.settingsMcpPinsPendingDescription,
                style: t.sm.copyWith(color: c.foregroundSubtle, height: 1.5),
              ),
              if (_error != null) ...[
                const SizedBox(height: 8),
                Text(
                  _error!,
                  style: t.sm.copyWith(color: c.destructive),
                ),
              ],
              for (final server in servers) ...[
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        server,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.base.copyWith(
                          color: c.foreground,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                    ),
                    SettingsPillButton(
                      label: l.settingsMcpPinsApprove,
                      primary: true,
                      onPressed: _busy || _c.onMcpPinApprove == null
                          ? null
                          : () => _approve(server, null),
                    ),
                  ],
                ),
                const SizedBox(height: 4),
                for (final i in byServer[server]!)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 4),
                    child: Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Wrap(
                                spacing: 6,
                                runSpacing: 2,
                                crossAxisAlignment: WrapCrossAlignment.center,
                                children: [
                                  Text(
                                    i.tool,
                                    style: t.sm.copyWith(
                                      color: c.foreground,
                                      fontWeight: FontWeight.w500,
                                    ),
                                  ),
                                  SettingsStatusBadge(
                                    tone: i.status == 'changed'
                                        ? SettingsTone.red
                                        : SettingsTone.amber,
                                    label: i.status == 'changed'
                                        ? l.settingsMcpPinsStatusChanged
                                        : l.settingsMcpPinsStatusNew,
                                  ),
                                ],
                              ),
                              if (i.description != null)
                                Text(
                                  i.description!,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: t.caption
                                      .copyWith(color: c.foregroundSubtle),
                                ),
                            ],
                          ),
                        ),
                        TextButton(
                          onPressed: _busy || _c.onMcpPinApprove == null
                              ? null
                              : () => _approve(server, [i.tool]),
                          child: Text(l.settingsMcpPinsApprove),
                        ),
                      ],
                    ),
                  ),
              ],
            ],
          ),
        ),
      ],
    );
  }
}
