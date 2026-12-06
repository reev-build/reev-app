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
/// - Installed group (title + count) with header actions refresh / new, and
///   import: the MCP servers another agent left on this machine, read through
///   mcp-sync listLocalUserMcpCandidates and written by importMcpServers.
/// - Rows: cable icon in a size-9 bg-background tile with a size-4 status
///   dot on the corner that carries the status reason tooltip, name +
///   scope badge + tool-count chip, description `type - command args` /
///   `type - url`, enable Switch, and the failure presentation (reason in
///   subtle text + info button opening the raw error).
/// - Row tap opens the form only for editable (zcode-source) servers;
///   the form carries the reference delete action when editing.
/// - Load state from mcpServersLoad: a loading or failed list never reads
///   as "no servers yet", and rows already on screen survive a refresh.
/// - Empty state (reference install-empty keys) with a New server action.
///
/// Cuts vs the reference (flagged to parent): workspace trust flow (the
/// load path lists user-directory servers only), OAuth "open
/// authorization" (mcp/list never returns an authorizationUrl on this
/// path), plugin MCP groups, remote sync.
class McpSection extends StatefulWidget {
  const McpSection({super.key, required this.scope});
  final SectionScope scope;

  /// Localized reason for a failed server (mcp/list failureKind).
  ///
  /// The reference resolves `settings.mcp.failure.<kind>` for all 19 kinds
  /// (MCP_SERVER_FAILURE_KINDS, shared/src/zcode-protocol) and falls back
  /// to connection_failed. The hub can only emit the five wire strings
  /// below today (reev-android mcp_status.rs map_failure, by substring), so
  /// the other fourteen stay unmapped until the hub can emit them: a
  /// guessed snake_case string would show a confident, wrong reason.
  /// Unknown and missing kinds fall back to connection_failed, as the
  /// reference does (pluginManagedResourceGroups.ts).
  static String failureText(ReevL10n l, String? kind) => switch (kind) {
    'runtime_unavailable' => l.settingsMcpFailureRuntimeUnavailable,
    'process_start_failed' => l.settingsMcpFailureProcessStartFailed,
    'connection_timeout' => l.settingsMcpFailureConnectionTimeout,
    'not_authenticated' => l.settingsMcpFailureNotAuthenticated,
    'connection_failed' => l.settingsMcpFailureConnectionFailed,
    _ => l.settingsMcpFailureConnectionFailed,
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
      builder: (ctx) {
        final c = ctx.colors;
        return AlertDialog(
          title: Text(l.settingsMcpDeleteConfirmTitle(item.name)),
          content: Text(l.settingsMcpDeleteConfirmDescription),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx, false),
              child: Text(l.commonCancel),
            ),
            // Reference: a destructive confirm, not a neutral one.
            FilledButton(
              style: FilledButton.styleFrom(
                backgroundColor: c.destructive,
                foregroundColor: c.destructiveForeground,
              ),
              onPressed: () => Navigator.pop(ctx, true),
              child: Text(l.settingsMcpDeleteConfirmAction),
            ),
          ],
        );
      },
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
              // Drawn only when the host wiring is present: a menu item that
              // opens nothing is the dead button this section refuses.
              onImport: _c.onMcpImport == null
                  ? null
                  : () => _c.onMcpImport!(
                      {for (final i in all) i.name.toLowerCase()}),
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
          // Load state before empty: an unloaded or failed fetch must never
          // read as "no servers yet" (the false-empty class). Rows already
          // on screen stay during a refresh, with a quiet progress line.
          if (all.isNotEmpty && _c.mcpServersLoad.phase != LoadPhase.ready)
            SettingsLoadStateBody(
              load: _c.mcpServersLoad,
              hasStaleContent: true,
            ),
          if (all.isEmpty && _c.mcpServersLoad.phase != LoadPhase.ready)
            SettingsLoadStateBody(load: _c.mcpServersLoad)
          else if (all.isEmpty)
            SettingsEmpty(
              icon: Icons.cable_outlined,
              title: l.settingsPluginMcpEmptyInstalledTitle,
              body: l.settingsPluginMcpEmptyInstalledDescription,
              // Two real actions, no dead ones: write one by hand, or import
              // the servers another agent left on this machine. The import
              // button is drawn only when the host wiring is present, and the
              // add action keeps the same label the header uses so the action
              // has one name.
              action: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  ReevButton(
                    label: l.settingsMcpCreateOpen,
                    onPressed: () => _openForm(null),
                  ),
                  if (_c.onMcpImport != null) ...[
                    const SizedBox(width: 8),
                    ReevButton(
                      label: l.settingsMcpImportAction,
                      onPressed: () => _c.onMcpImport!(const <String>{}),
                    ),
                  ],
                ],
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

    // Our deviation from the reference, kept on purpose (parent decision
    // 2026-12-05): the TSX prints `type · url` / `type · command args` for
    // every scope. Workspace rows here show the type alone, because a
    // workspace URL or arg list can carry a token and this list lives on a
    // phone.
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
            // Cable tile with the status dot on the corner (reference
            // data-mcp-status-dot-placement="icon-corner": size-9 tile on
            // bg-background, size-4 dot backing, dot size-2.5, spinner
            // size-3).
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
                      color: c.background,
                      borderRadius: BorderRadius.circular(12),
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
                    child: Tooltip(
                      message: reason,
                      child: Container(
                        width: 16,
                        height: 16,
                        decoration: BoxDecoration(
                          color: c.background,
                          shape: BoxShape.circle,
                        ),
                        alignment: Alignment.center,
                        child: item.status == McpStatus.connecting
                            ? SizedBox(
                                width: 12,
                                height: 12,
                                child: CircularProgressIndicator(
                                  strokeWidth: 1.5,
                                  color: dotColor,
                                ),
                              )
                            : Container(
                                width: 10,
                                height: 10,
                                decoration: BoxDecoration(
                                  color: dotColor,
                                  shape: BoxShape.circle,
                                ),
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

/// Reference McpFailurePresentation: the localized reason in ordinary
/// subtle text (red belongs to the status dot alone) plus a small info
/// button that opens the raw host error as selectable mono text.
class _FailureBlock extends StatelessWidget {
  const _FailureBlock({required this.item, required this.reason});
  final McpServerItem item;
  final String reason;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final l = ReevL10n.of(context);
    final error = item.error ?? '';
    return Padding(
      padding: const EdgeInsetsDirectional.only(top: 4),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Flexible(
            child: Text(
              reason,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
          ),
          if (error.isNotEmpty) ...[
            const SizedBox(width: 4),
            // Own tap target: opening the details must not open the form.
            InkResponse(
              onTap: () => _showDetails(context, error, l),
              radius: 16,
              child: Semantics(
                button: true,
                label: l.settingsMcpFailureTechnicalDetails,
                child: Padding(
                  padding: const EdgeInsets.all(4),
                  child: Icon(
                    Icons.info_outline,
                    size: 14,
                    color: c.foregroundSubtlest,
                  ),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }

  /// Reference: a popover anchored to the info button (w-80, capped to the
  /// viewport minus a gutter) holding the title and the raw error in mono,
  /// selectable, scrolling past 160. On a phone that is a compact dialog at
  /// the same width, so the text keeps a readable measure.
  void _showDetails(BuildContext context, String error, ReevL10n l) {
    final maxWidth = MediaQuery.sizeOf(context).width - 16;
    showDialog<void>(
      context: context,
      builder: (ctx) {
        final c = ctx.colors;
        final t = ctx.typography;
        return Dialog(
          insetPadding: const EdgeInsets.all(8),
          backgroundColor: c.card,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(12),
            side: BorderSide(color: c.border),
          ),
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: maxWidth < 320 ? maxWidth : 320,
            ),
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l.settingsMcpFailureTechnicalDetails,
                    style: t.sm.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                  const SizedBox(height: 8),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxHeight: 160),
                    child: SingleChildScrollView(
                      child: SelectableText(
                        error,
                        style: t.xs.copyWith(
                          color: c.foregroundSubtle,
                          fontFamily: 'monospace',
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}
