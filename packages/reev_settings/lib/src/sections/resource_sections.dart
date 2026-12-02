import 'dart:async';

import 'package:reev_l10n/reev_l10n.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';
import 'forms.dart';

/// Shared shape of the Skills/Commands/Hooks/MCP/Plugins/Subagents sections:
/// description + header actions, search, grouped resource list, empty states.
class _ResourceSection<T> extends StatefulWidget {
  const _ResourceSection({
    required this.scope,
    required this.description,
    required this.searchHint,
    required this.items,
    required this.matches,
    required this.rowBuilder,
    required this.groupTitle,
    required this.emptyTitle,
    required this.emptyBody,
    required this.searchEmpty,
    required this.emptyIcon,
    this.onNew,
    this.newLabel,
    this.onImport,
    this.extraGroups,
    this.formBuilder,
  });

  /// Sub-page form (new / edit). When set, header "new" and row taps open it.
  final Widget Function(BuildContext context, T? editing, VoidCallback close)?
  formBuilder;
  final SectionScope scope;
  final String? description;
  final String searchHint;
  final List<T> items;
  final bool Function(T item, String q) matches;
  final Widget Function(BuildContext context, T item) rowBuilder;
  final String groupTitle, emptyTitle, searchEmpty;
  final String? emptyBody;
  final IconData emptyIcon;
  final VoidCallback? onNew, onImport;
  final String? newLabel;
  final List<Widget> Function(String query)? extraGroups;
  @override
  State<_ResourceSection<T>> createState() => _ResourceSectionState<T>();
}

class _ResourceSectionState<T> extends State<_ResourceSection<T>> {
  final _q = TextEditingController();
  bool _formOpen = false;
  T? _editing;
  void _open(T? item) => setState(() {
    _formOpen = true;
    _editing = item;
  });
  void _close() => setState(() {
    _formOpen = false;
    _editing = null;
  });
  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    if (_formOpen && widget.formBuilder != null)
      return widget.formBuilder!(context, _editing, _close);
    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final query = _q.text.trim().toLowerCase();
        final shown = [
          for (final i in widget.items)
            if (query.isEmpty || widget.matches(i, query)) i,
        ];
        return SectionStack(
          gap: 16,
          children: [
            ResourceSectionHeader(
              description: widget.description,
              actions: SettingsResourceHeaderActions(
                onImport: widget.onImport,
                onNew: widget.formBuilder != null
                    ? () => _open(null)
                    : widget.onNew,
                newLabel: widget.newLabel,
              ),
            ),
            SettingsSearchField(
              controller: _q,
              hint: widget.searchHint,
              clearLabel: l.settingsSearchClear,
            ),
            if (widget.items.isEmpty)
              SettingsEmpty(
                icon: widget.emptyIcon,
                title: widget.emptyTitle,
                body: widget.emptyBody,
              )
            else if (shown.isEmpty)
              SettingsEmpty(icon: Icons.search_off, title: widget.searchEmpty)
            else
              SettingsResourceGroup(
                title: widget.groupTitle,
                count: shown.length,
                children: [
                  for (final i in shown)
                    widget.formBuilder == null
                        ? widget.rowBuilder(context, i)
                        : GestureDetector(
                            behavior: HitTestBehavior.deferToChild,
                            onTap: () => _open(i),
                            child: widget.rowBuilder(context, i),
                          ),
                ],
              ),
            ...?widget.extraGroups?.call(query),
          ],
        );
      },
    );
  }
}

Widget _scopeBadge(SectionScope s, {required bool workspace}) =>
    SettingsScopeBadge(
      scope: workspace ? SettingsScope.workspace : SettingsScope.user,
      label: workspace ? s.l.settingsScopeWorkspace : s.l.settingsScopeUser,
    );

class McpSection extends StatelessWidget {
  const McpSection({super.key, required this.scope});
  final SectionScope scope;

  /// Localized reason for a failed server (overlay 84 mcp/list failureKind).
  static String failureText(ReevL10n l, String? kind) => switch (kind) {
        'runtime_unavailable' => l.settingsMcpFailureRuntimeUnavailable,
        'process_start_failed' => l.settingsMcpFailureProcessStartFailed,
        'connection_timeout' => l.settingsMcpFailureConnectionTimeout,
        'not_authenticated' => l.settingsMcpFailureNotAuthenticated,
        'connection_failed' => l.settingsMcpFailureConnectionFailed,
        _ => l.settingsMcpStatusErrorReason,
      };

  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final col = context.colors;
    ({SettingsTone tone, String reason}) status(McpServerItem s) =>
        switch (s.status) {
          McpStatus.connected => (
            tone: SettingsTone.green,
            reason: l.settingsMcpStatusConnectedReason,
          ),
          McpStatus.connecting => (
            tone: SettingsTone.amber,
            reason: l.settingsMcpStatusConnectingReason,
          ),
          McpStatus.failed => (
            tone: SettingsTone.red,
            reason: failureText(l, s.failureKind),
          ),
          McpStatus.needsAuth => (
            tone: SettingsTone.amber,
            reason: l.settingsMcpOauthOpenAuthorization,
          ),
          McpStatus.disabled => (
            tone: SettingsTone.muted,
            reason: l.settingsMcpStatusDisconnectedReason,
          ),
        };
    return _ResourceSection<McpServerItem>(
      scope: scope,
      formBuilder: (context, item, close) => McpServerForm(
        scope: scope,
        initial: item == null
            ? null
            : McpFormValue(
                name: item.name,
                type: item.type,
                command: item.command,
                args: item.args,
                url: item.url,
                workspace: item.scopeIsWorkspace,
              ),
        onClose: close,
        onSave: (v) {
          final config = mcpFormConfig(v);
          final next = McpServerItem(
            name: v.name.trim(),
            type: v.type,
            // A saved config starts a fresh connect attempt host-side; the
            // mcp/list refresh writes the real outcome.
            status: McpStatus.connecting,
            toolCount: item?.toolCount ?? 0,
            scopeIsWorkspace: v.workspace,
            command: v.command.trim(),
            args: v.args.trim(),
            url: v.url.trim(),
          );
          scope.c.update(
            (s) => s.mcpServers = item == null
                ? [...s.mcpServers, next]
                : [for (final k in s.mcpServers) k == item ? next : k],
          );
          // Persist through the hub (mcp-sync saveMcpToUserDirectory);
          // a failure reloads from the hub, reverting the row.
          if (scope.c.onMcpSave != null) {
            unawaited(scope.c.onMcpSave!(next, config));
          }
          close();
        },
      ),
      description: l.settingsMcpDescription,
      searchHint: l.settingsMcpSearchPlaceholder,
      items: scope.c.mcpServers,
      matches: (i, q) => i.name.toLowerCase().contains(q),
      groupTitle: l.settingsPluginMcpInstalled,
      emptyTitle: l.settingsMcpEmptyTitle,
      emptyBody: l.settingsMcpEmptyDescription,
      searchEmpty: l.settingsPluginMcpSearchEmpty,
      emptyIcon: Icons.cable_outlined,
      newLabel: l.settingsPluginMcpNewServer,
      rowBuilder: (context, i) {
        final st = status(i);
        return SettingsResourceRow(
          title: i.name,
          subtitle: st.reason,
          leading: SettingsStatusDot(tone: st.tone),
          badges: [
            _scopeBadge(scope, workspace: i.scopeIsWorkspace),
            SettingsBadge(i.type),
          ],
          trailing: i.status == McpStatus.needsAuth
              ? ReevButton(
                  label: l.settingsMcpOauthOpenAuthorization,
                  variant: ReevButtonVariant.secondary,
                  onPressed: null,
                )
              : Text(
                  l.settingsMcpStatusToolCount(i.toolCount),
                  style: context.typography.sm.copyWith(
                    color: col.foregroundSubtle,
                  ),
                ),
        );
      },
    );
  }
}

class SkillsSection extends StatelessWidget {
  const SkillsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    String scopeLabel(String s) => switch (s) {
      'workspace' => l.settingsScopeWorkspace,
      'plugin' => l.settingsSkillsScopePlugin,
      _ => l.settingsScopeUser,
    };
    return _ResourceSection<SkillItem>(
      scope: scope,
      description: l.settingsSkillsDescription,
      searchHint: l.settingsSkillsSearchPlaceholder,
      items: scope.c.skills,
      matches: (i, q) =>
          i.name.toLowerCase().contains(q) ||
          (i.description ?? '').toLowerCase().contains(q),
      groupTitle: l.settingsPluginSkillsInstalled,
      emptyTitle: l.settingsPluginSkillsEmptyInstalledTitle,
      emptyBody: l.settingsPluginSkillsEmptyInstalledDescription,
      searchEmpty: l.settingsPluginSkillsSearchEmpty,
      emptyIcon: Icons.auto_fix_high_outlined,
      newLabel: l.settingsPluginSkillsNewSkill,
      rowBuilder: (context, i) => SettingsResourceRow(
        title: i.name,
        subtitle: i.description ?? l.settingsSkillsNoDescription,
        badges: [
          SettingsScopeBadge(
            scope: i.scope == 'workspace'
                ? SettingsScope.workspace
                : SettingsScope.user,
            label: scopeLabel(i.scope),
          ),
        ],
        trailing: SettingsSwitch(
          value: i.enabled,
          label: i.name,
          onChanged: (v) {
            scope.c.update(
              (s) => s.skills = [
                for (final k in s.skills)
                  k == i
                      ? SkillItem(
                          name: k.name,
                          id: k.id,
                          description: k.description,
                          scope: k.scope,
                          enabled: v,
                        )
                      : k,
              ],
            );
            scope.c.onSkillToggle?.call(i, v);
          },
        ),
      ),
    );
  }
}

class CommandsSection extends StatelessWidget {
  const CommandsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    return _ResourceSection<CommandItem>(
      scope: scope,
      formBuilder: (context, item, close) => CommandForm(
        scope: scope,
        initial: item == null
            ? null
            : CommandFormValue(
                name: item.name,
                description: item.description ?? '',
                workspace: item.scopeIsWorkspace,
              ),
        onClose: close,
        onSave: (v) {
          final next = CommandItem(
            name: v.name,
            description: v.description.isEmpty ? null : v.description,
            scopeIsWorkspace: v.workspace,
          );
          scope.c.update(
            (s) => s.commands = item == null
                ? [...s.commands, next]
                : [for (final k in s.commands) k == item ? next : k],
          );
          close();
        },
      ),
      description: l.settingsCommandsDescription,
      searchHint: l.settingsCommandsSearchPlaceholder,
      items: scope.c.commands,
      matches: (i, q) =>
          i.name.toLowerCase().contains(q) ||
          (i.description ?? '').toLowerCase().contains(q),
      groupTitle: l.settingsPluginCommandsInstalled,
      emptyTitle: l.settingsPluginCommandsEmptyInstalledTitle,
      emptyBody: l.settingsPluginCommandsEmptyInstalledDescription,
      searchEmpty: l.settingsPluginCommandsSearchEmpty,
      emptyIcon: Icons.terminal,
      newLabel: l.settingsCommandsAddNew,
      rowBuilder: (context, i) => SettingsResourceRow(
        title: '/${i.name}',
        subtitle: i.description,
        badges: [_scopeBadge(scope, workspace: i.scopeIsWorkspace)],
        trailing: Icon(
          Icons.chevron_right,
          color: context.colors.foregroundSubtle,
          textDirection: Directionality.of(context),
        ),
      ),
    );
  }
}

class HooksSection extends StatelessWidget {
  const HooksSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    return _ResourceSection<HookItem>(
      scope: scope,
      formBuilder: (context, item, close) => HookForm(
        scope: scope,
        initial: item == null
            ? null
            : HookFormValue(
                event: item.event,
                command: item.command,
                workspace: item.scopeIsWorkspace,
              ),
        onClose: close,
        onSave: (v) {
          final next = HookItem(
            event: v.event,
            command: v.command,
            scopeIsWorkspace: v.workspace,
          );
          scope.c.update(
            (s) => s.hooks = item == null
                ? [...s.hooks, next]
                : [for (final k in s.hooks) k == item ? next : k],
          );
          close();
        },
      ),
      description: l.settingsHooksDescription,
      searchHint: l.settingsHooksSearchPlaceholder,
      items: scope.c.hooks,
      matches: (i, q) =>
          i.event.toLowerCase().contains(q) ||
          i.command.toLowerCase().contains(q),
      groupTitle: l.settingsHooksGroupConfigured,
      emptyTitle: l.settingsPluginHooksEmptyInstalledTitle,
      emptyBody: l.settingsPluginHooksEmptyInstalledDescription,
      searchEmpty: l.settingsHooksSearchEmpty,
      emptyIcon: Icons.anchor,
      newLabel: l.settingsHooksAdd,
      rowBuilder: (context, i) => SettingsResourceRow(
        title: i.event,
        subtitle: i.command,
        badges: [_scopeBadge(scope, workspace: i.scopeIsWorkspace)],
        trailing: Icon(
          Icons.chevron_right,
          color: context.colors.foregroundSubtle,
        ),
      ),
      extraGroups: (_) => [
        Text(
          l.settingsHooksSessionSnapshot,
          style: context.typography.base.copyWith(
            color: context.colors.foregroundSubtle,
          ),
        ),
      ],
    );
  }
}

class PluginsListSection extends StatelessWidget {
  const PluginsListSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final installed = scope.c.plugins.where((p) => !p.builtIn).toList();
    final builtIn = scope.c.plugins.where((p) => p.builtIn).toList();
    Widget row(PluginItem p) => SettingsResourceRow(
      title: p.name,
      subtitle: p.description,
      badges: [
        SettingsBadge('\u2066v${p.version}\u2069'),
        if (p.updateTo != null)
          SettingsStatusBadge(
            tone: SettingsTone.amber,
            label: settingsIsolateVersion(
              l.settingsPluginsDetailUpdateAvailable(p.updateTo!),
            ),
          ),
      ],
      trailing: SettingsSwitch(
        value: p.enabled,
        label: p.name,
        onChanged: (v) => scope.c.update(
          (s) => s.plugins = [
            for (final k in s.plugins)
              k == p
                  ? PluginItem(
                      name: k.name,
                      version: k.version,
                      description: k.description,
                      enabled: v,
                      builtIn: k.builtIn,
                      updateTo: k.updateTo,
                    )
                  : k,
          ],
        ),
      ),
    );
    return _ResourceSection<PluginItem>(
      scope: scope,
      description: l.settingsPluginsDescription,
      searchHint: l.settingsPluginsSearchPlaceholder,
      items: installed,
      matches: (i, q) => i.name.toLowerCase().contains(q),
      groupTitle: l.settingsPluginPluginsInstalled,
      emptyTitle: l.settingsPluginPluginsEmptyInstalledTitle,
      emptyBody: l.settingsPluginPluginsEmptyInstalledDescription,
      searchEmpty: l.settingsPluginsStoreSearchEmpty,
      emptyIcon: Icons.extension_outlined,
      newLabel: l.settingsPluginPluginsBrowse,
      rowBuilder: (context, p) => row(p),
      extraGroups: (q) {
        final b = [
          for (final p in builtIn)
            if (q.isEmpty || p.name.toLowerCase().contains(q)) p,
        ];
        if (b.isEmpty) return const [];
        return [
          SettingsResourceGroup(
            title: l.settingsPluginPluginsBuiltIn,
            count: b.length,
            children: [for (final p in b) row(p)],
          ),
        ];
      },
    );
  }
}

/// `plugin` section: tab host (Plugins / MCP / Skills) like PluginsSection.tsx.
class PluginTabsSection extends StatefulWidget {
  const PluginTabsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<PluginTabsSection> createState() => _PluginTabsSectionState();
}

class _PluginTabsSectionState extends State<PluginTabsSection> {
  String _tab = 'plugins';
  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    return SectionStack(
      gap: 16,
      children: [
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: SettingsSegmentedTabs<String>(
            items: [
              (value: 'plugins', label: l.settingsPluginTabPlugins),
              (value: 'mcps', label: l.settingsPluginTabMcps),
              (value: 'skills', label: l.settingsPluginTabSkills),
            ],
            value: _tab,
            onChanged: (v) => setState(() => _tab = v),
          ),
        ),
        switch (_tab) {
          'mcps' => McpSection(scope: widget.scope),
          'skills' => SkillsSection(scope: widget.scope),
          _ => PluginsListSection(scope: widget.scope),
        },
      ],
    );
  }
}

class SubagentsSection extends StatelessWidget {
  const SubagentsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final user = scope.c.subagents.where((s) => !s.builtIn).toList();
    final builtIn = scope.c.subagents.where((s) => s.builtIn).toList();
    Widget row(SubagentItem s, {required bool toggle}) => SettingsResourceRow(
      title: s.name,
      subtitle: s.description ?? l.settingsSubagentsNoDescription,
      badges: [
        SettingsBadge(
          s.toolsCount == null
              ? l.settingsSubagentsToolsAll
              : l.settingsSubagentsToolsCount(s.toolsCount!),
        ),
      ],
      trailing: toggle
          ? SettingsSwitch(
              value: s.enabled,
              label: l.settingsSubagentsToggleAria(s.name),
              onChanged: (v) => scope.c.update(
                (c) => c.subagents = [
                  for (final k in c.subagents)
                    k == s
                        ? SubagentItem(
                            name: k.name,
                            description: k.description,
                            toolsCount: k.toolsCount,
                            builtIn: k.builtIn,
                            enabled: v,
                          )
                        : k,
                ],
              ),
            )
          : null,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SettingsGroupCard(
          children: [
            SettingsRow(
              label: l.subagentsPageMaxConcurrentTitle,
              description: l.subagentsPageMaxConcurrentHint,
              control: SettingsCountStepper(
                value: scope.c.subagentMaxConcurrent,
                min: 1,
                max: 16,
                label: l.subagentsPageMaxConcurrentTitle,
                decreaseLabel: l.subagentsPageDecrease,
                increaseLabel: l.subagentsPageIncrease,
                onChanged: scope.c.setSubagentMaxConcurrent,
              ),
            ),
          ],
        ),
        const SizedBox(height: 16),
        _subagentList(scope, l, user, builtIn, row),
      ],
    );
  }

  Widget _subagentList(
    SectionScope scope,
    ReevL10n l,
    List<SubagentItem> user,
    List<SubagentItem> builtIn,
    Widget Function(SubagentItem, {required bool toggle}) row,
  ) {
    return _ResourceSection<SubagentItem>(
      scope: scope,
      description: l.settingsSubagentsDescription,
      searchHint: l.settingsSubagentsSearchPlaceholder,
      items: user,
      matches: (i, q) =>
          i.name.toLowerCase().contains(q) ||
          (i.description ?? '').toLowerCase().contains(q),
      groupTitle: l.settingsSubagentsGroupUser,
      emptyTitle: l.settingsSubagentsEmpty,
      emptyBody: null,
      searchEmpty: l.settingsSubagentsEmpty,
      emptyIcon: Icons.smart_toy_outlined,
      newLabel: l.settingsSubagentsAddNew,
      rowBuilder: (context, s) => row(s, toggle: true),
      extraGroups: (q) {
        final b = [
          for (final s in builtIn)
            if (q.isEmpty || s.name.toLowerCase().contains(q)) s,
        ];
        if (b.isEmpty) return const [];
        return [
          SettingsResourceGroup(
            title: l.settingsSubagentsGroupBuiltIn,
            count: b.length,
            children: [for (final s in b) row(s, toggle: false)],
          ),
        ];
      },
    );
  }
}
