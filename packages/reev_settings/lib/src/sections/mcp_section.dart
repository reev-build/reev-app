import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'mcp_pins_card.dart';
import 'common.dart';
import 'forms.dart';

/// MCP servers section, ported to the reference standard
/// (zcode v4.0.0 McpSettingsSection.tsx + McpServerList.tsx +
/// McpFailurePresentation.tsx):
///
/// - Installed group (title + count) with header actions
///   refresh / new (import: backend exists, dialog deferred - flagged).
/// - Rows: cable icon in a size-9 rounded tile with the status dot on the
///   corner, name + tool-count chip + scope badge, description
///   `type - command args` / `type - url`, enable Switch, failure
///   presentation (localized reason + expandable technical details).
/// - Row tap opens the form only for editable (zcode-source) servers;
///   the form carries the reference delete action when editing.
/// - Empty state with a New server action.
///
/// Cuts vs the reference (flagged to parent): workspace trust flow (the
/// load path lists user-directory servers only), OAuth "open
/// authorization" (mcp/list never returns an authorizationUrl on this
/// path), plugin MCP groups, remote sync.
class McpSection extends StatefulWidget {
  const McpSection({super.key, required this.scope});
  final SectionScope scope;

  /// Localized reason for a failed server (mcp/list failureKind).
  static String failureText(ReevL10n l, String? kind) => switch (kind) {
    'runtime_unavailable' => l.settingsMcpFailureRuntimeUnavailable,
    'process_start_failed' => l.settingsMcpFailureProcessStartFailed,
    'connection_timeout' => l.settingsMcpFailureConnectionTimeout,
    'not_authenticated' => l.settingsMcpFailureNotAuthenticated,
    'connection_failed' => l.settingsMcpFailureConnectionFailed,
    _ => l.settingsMcpStatusErrorReason,
  };

  @override
  State<McpSection> createState() => _McpSectionState();
}

class _McpSectionState extends State<McpSection> {
  final _q = TextEditingController();
  bool _busy = false;
  bool _formOpen = false;
  McpServerItem? _editing;
  String? _error;

  SettingsController get _c => widget.scope.c;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  void _openForm(McpServerItem? item) => setState(() {
    _formOpen = true;
    _editing = item;
    _error = null;
  });

  void _closeForm() => setState(() {
    _formOpen = false;
    _editing = null;
  });

  Future<void> _refresh() async {
    final hook = _c.onMcpRefresh;
    if (hook == null || _busy) return;
    setState(() => _busy = true);
    await hook();
    if (mounted) setState(() => _busy = false);
  }

  void _toggle(McpServerItem item, bool v) {
    _c.update(
      (s) => s.mcpServers = [
        for (final k in s.mcpServers)
          k == item
              ? McpServerItem(
                  name: k.name,
                  type: k.type,
                  status: v ? McpStatus.connecting : McpStatus.disabled,
                  toolCount: k.toolCount,
                  scopeIsWorkspace: k.scopeIsWorkspace,
                  pluginName: k.pluginName,
                  error: k.error,
                  failureKind: k.failureKind,
                  command: k.command,
                  args: k.args,
                  url: k.url,
                  enabled: v,
                  editable: k.editable,
                )
              : k,
      ],
    );
    _c.onMcpToggle?.call(item, v);
  }

  Future<void> _delete(McpServerItem item) async {
    final l = widget.scope.l;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsMcpDeleteConfirmTitle(item.name)),
        content: Text(l.settingsMcpDeleteConfirmDescription),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: Text(l.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(l.settingsMcpDeleteConfirmAction),
          ),
        ],
      ),
    );
    if (ok != true) return;
    final hook = _c.onMcpDelete;
    if (hook == null) return;
    final err = await hook(item);
    if (!mounted) return;
    if (err != null) {
      setState(() => _error = err);
    } else {
      _c.update(
        (s) => s.mcpServers = [
          for (final k in s.mcpServers)
            if (k != item) k,
        ],
      );
      _closeForm();
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    if (_formOpen) {
      return McpServerForm(
        scope: widget.scope,
        initial: _editing == null
            ? null
            : McpFormValue(
                name: _editing!.name,
                type: _editing!.type,
                command: _editing!.command,
                args: _editing!.args,
                url: _editing!.url,
                workspace: _editing!.scopeIsWorkspace,
              ),
        onClose: _closeForm,
        onDelete: _editing == null ? null : () => _delete(_editing!),
        onSave: (v) {
          final config = mcpFormConfig(v);
          final next = McpServerItem(
            name: v.name.trim(),
            type: v.type,
            // A saved config starts a fresh connect attempt host-side; the
            // mcp/list refresh writes the real outcome.
            status: McpStatus.connecting,
            toolCount: _editing?.toolCount ?? 0,
            scopeIsWorkspace: v.workspace,
            command: v.command.trim(),
            args: v.args.trim(),
            url: v.url.trim(),
          );
          _c.update(
            (s) => s.mcpServers = _editing == null
                ? [...s.mcpServers, next]
                : [for (final k in s.mcpServers) k == _editing ? next : k],
          );
          // Persist through the hub (mcp-sync saveMcpToUserDirectory);
          // a failure reloads from the hub, reverting the row.
          if (_c.onMcpSave != null) {
            unawaited(_c.onMcpSave!(next, config));
          }
          _closeForm();
        },
      );
    }

    final all = _c.mcpServers;

    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final query = _q.text.trim().toLowerCase();
        bool matches(McpServerItem i) =>
            query.isEmpty ||
            i.name.toLowerCase().contains(query) ||
            i.command.toLowerCase().contains(query) ||
            i.url.toLowerCase().contains(query);
        final shown = all.where(matches).toList();
        return SectionStack(
        gap: 16,
        children: [
          ResourceSectionHeader(
            description: l.settingsMcpDescription,
            actions: SettingsResourceHeaderActions(
              onRefresh: _c.onMcpRefresh == null || _busy ? null : _refresh,
              refreshing: _busy,
              onNew: () => _openForm(null),
              newLabel: l.settingsMcpCreateOpen,
            ),
          ),
          // Withheld-tool approval gate (pinning): above the list, per the
          // parent's placement instruction. Gated here, not inside the
          // card: SectionStack charges a gap for every child.
          if (_c.mcpPendingPins.isNotEmpty)
            McpPendingPinsCard(scope: widget.scope),
          SettingsSearchField(
            controller: _q,
            hint: l.settingsMcpSearchPlaceholder,
            clearLabel: l.settingsSearchClear,
          ),
          if (_error != null)
            Text(
              _error!,
              style: context.typography.sm.copyWith(
                color: context.colors.destructive,
              ),
            ),
          if (all.isEmpty)
            SettingsEmpty(
              icon: Icons.cable_outlined,
              title: l.settingsMcpEmptyTitle,
              body: l.settingsMcpEmptyDescription,
              action: ReevButton(
                label: l.settingsPluginMcpNewServer,
                onPressed: () => _openForm(null),
              ),
            )
          else if (shown.isEmpty)
            SettingsEmpty(
              icon: Icons.search_off,
              title: l.settingsPluginMcpSearchEmpty,
            )
          else
            SettingsResourceGroup(
              title: l.settingsPluginMcpInstalled,
              count: shown.length,
              children: [for (final i in shown) _McpRow(section: this, item: i)],
            ),
          ],
        );
      },
    );
  }
}

class _McpRow extends StatelessWidget {
  const _McpRow({required this.section, required this.item});
  final _McpSectionState section;
  final McpServerItem item;

  @override
  Widget build(BuildContext context) {
    final l = section.widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final failed =
        item.status == McpStatus.failed || item.status == McpStatus.needsAuth;
    final (dotColor, reason) = switch (item.status) {
      McpStatus.connected => (c.success, l.settingsMcpStatusConnectedReason),
      McpStatus.connecting => (c.warning, l.settingsMcpStatusConnectingReason),
      McpStatus.failed => (c.destructive, McpSection.failureText(l, item.failureKind)),
      McpStatus.needsAuth => (c.destructive, McpSection.failureText(l, item.failureKind)),
      McpStatus.disabled => (c.foregroundSubtlest, l.settingsMcpStatusDisconnectedReason),
    };

    // Reference description: user scope shows `type - command args` /
    // `type - url`; workspace scope shows only the type (credentials in
    // args/URL must not leak into the list).
    final description = item.scopeIsWorkspace
        ? item.type
        : item.url.isNotEmpty
            ? '${item.type} · ${item.url}'
            : item.command.isNotEmpty
                ? '${item.type} · ${
                    item.args.isEmpty ? item.command : '${item.command} ${item.args}'}'
                : item.type;

    return InkWell(
      onTap: item.editable ? () => section._openForm(item) : null,
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 14,
          vertical: 10,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Cable tile with the status dot on the corner (reference:
            // data-mcp-status-dot-placement="icon-corner").
            SizedBox(
              width: 40,
              height: 40,
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  Container(
                    width: 36,
                    height: 36,
                    decoration: BoxDecoration(
                      color: c.surface,
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Icon(
                      Icons.cable,
                      size: 16,
                      color: c.foregroundSubtle,
                    ),
                  ),
                  PositionedDirectional(
                    end: 0,
                    bottom: 0,
                    child: Container(
                      width: 14,
                      height: 14,
                      decoration: BoxDecoration(
                        color: c.surface,
                        shape: BoxShape.circle,
                      ),
                      alignment: Alignment.center,
                      child: item.status == McpStatus.connecting
                          ? SizedBox(
                              width: 9,
                              height: 9,
                              child: CircularProgressIndicator(
                                strokeWidth: 1.5,
                                color: dotColor,
                              ),
                            )
                          : Container(
                              width: 8,
                              height: 8,
                              decoration: BoxDecoration(
                                color: dotColor,
                                shape: BoxShape.circle,
                              ),
                            ),
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 10),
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
                        item.name,
                        textDirection: settingsTextDirection(item.name, context),
                        style: t.base.copyWith(
                          color: c.foreground,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                      SettingsScopeBadge(
                        scope: item.scopeIsWorkspace
                            ? SettingsScope.workspace
                            : SettingsScope.user,
                        label: item.scopeIsWorkspace
                            ? l.settingsScopeWorkspace
                            : l.settingsScopeUser,
                      ),
                      SettingsBadge(
                        '\u2066${l.settingsMcpStatusToolCount(item.toolCount)}\u2069',
                      ),
                      Tooltip(message: reason, child: const SizedBox.shrink()),
                    ],
                  ),
                  Padding(
                    padding: const EdgeInsetsDirectional.only(top: 1),
                    child: Text(
                      description,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      textDirection: settingsTextDirection(description, context),
                      style: t.sm.copyWith(color: c.foregroundSubtle),
                    ),
                  ),
                  if (failed) _FailureBlock(item: item, reason: reason),
                ],
              ),
            ),
            const SizedBox(width: 12),
            SettingsSwitch(
              value: item.enabled,
              label: item.name,
              onChanged: (v) => section._toggle(item, v),
            ),
          ],
        ),
      ),
    );
  }
}

/// Reference McpFailurePresentation: the localized reason plus a
/// "technical details" disclosure carrying the raw host error.
class _FailureBlock extends StatefulWidget {
  const _FailureBlock({required this.item, required this.reason});
  final McpServerItem item;
  final String reason;

  @override
  State<_FailureBlock> createState() => _FailureBlockState();
}

class _FailureBlockState extends State<_FailureBlock> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final l = ReevL10n.of(context);
    return Padding(
      padding: const EdgeInsetsDirectional.only(top: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(widget.reason, style: t.sm.copyWith(color: c.destructive)),
          if (widget.item.error != null && widget.item.error!.isNotEmpty) ...[
            InkWell(
              onTap: () => setState(() => _open = !_open),
              child: Padding(
                padding: const EdgeInsetsDirectional.only(top: 2),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(
                      _open
                          ? Icons.keyboard_arrow_down
                          : Icons.keyboard_arrow_right,
                      size: 14,
                      color: c.foregroundSubtlest,
                    ),
                    Text(
                      l.settingsMcpFailureTechnicalDetails,
                      style: t.sm.copyWith(color: c.foregroundSubtlest),
                    ),
                  ],
                ),
              ),
            ),
            if (_open)
              Padding(
                padding: const EdgeInsetsDirectional.only(top: 2),
                child: Text(
                  widget.item.error!,
                  maxLines: 4,
                  overflow: TextOverflow.ellipsis,
                  style: t.sm.copyWith(
                    color: c.foregroundSubtle,
                    fontFamily: 'monospace',
                  ),
                ),
              ),
          ],
        ],
      ),
    );
  }
}
