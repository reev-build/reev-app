import 'mcp_section.dart';
import 'subagent_form.dart';
import 'subagent_model_override.dart';
import 'plugins_section.dart' show PluginsListSection;
import 'plugins_store_section.dart' show PluginsStoreSection;
export 'mcp_section.dart';

import 'package:reev_l10n/reev_l10n.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';

import 'skills_section.dart' show SkillsSection;
export 'skills_section.dart' show SkillsSection;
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
            if (widget.items.isEmpty &&
                (widget.extraGroups?.call(query).isNotEmpty ?? false))
              const SizedBox.shrink()
            else if (widget.items.isEmpty)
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

/// `plugin` section: tab host (Plugins / MCP / Skills) like PluginsSection.tsx.
class PluginTabsSection extends StatefulWidget {
  const PluginTabsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<PluginTabsSection> createState() => _PluginTabsSectionState();
}

class _PluginTabsSectionState extends State<PluginTabsSection> {
  String _tab = 'plugins';
  bool _store = false;
  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    // The store page replaces the whole tab area (reference:
    // PluginStorePage opens over the plugins settings page).
    if (_store) {
      return PluginsStoreSection(
        scope: widget.scope,
        onClose: () => setState(() => _store = false),
      );
    }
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
          _ => PluginsListSection(
            scope: widget.scope,
            onBrowseStore: widget.scope.c.availablePlugins.isEmpty &&
                    widget.scope.c.marketplaces.isEmpty
                ? null
                : () => setState(() => _store = true),
          ),
        },
      ],
    );
  }
}

/// Plugin agents grouped by owning plugin (reference: groupPluginAgentsById).
List<(String, List<SubagentItem>)> _byPlugin(List<SubagentItem> items) {
  final m = <String, List<SubagentItem>>{};
  for (final s in items) {
    final k = (s.pluginName ?? '').trim().isNotEmpty
        ? s.pluginName!.trim()
        : s.name.split(':').first;
    (m[k] ??= []).add(s);
  }
  return [for (final e in m.entries) (e.key, e.value)];
}

class SubagentsSection extends StatelessWidget {
  const SubagentsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  Widget build(BuildContext context) {
    final l = scope.l;
    final user = scope.c.subagents
        .where((s) => !s.builtIn && !s.fromPlugin)
        .toList();
    final builtIn = scope.c.subagents.where((s) => s.builtIn).toList();
    final plugin = scope.c.subagents.where((s) => s.fromPlugin).toList();
    Widget plainRow(SubagentItem s, {required bool toggle}) => SettingsResourceRow(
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
              onChanged: (v) {
                scope.c.update((c) => c.subagents = [
                      for (final k in c.subagents)
                        k == s ? k.copyWith(enabled: v) : k
                    ]);
                scope.c.onSubagentToggle?.call(s, v);
              },
            )
          : null,
    );
    Widget row(SubagentItem s, {required bool toggle}) {
      final base = plainRow(s, toggle: toggle);
      final hook = scope.c.onSubagentModelOverride;
      if (!s.supportsModelOverride || hook == null) return base;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          base,
          SubagentModelOverride(
            key: ValueKey('subagent.override.${s.id ?? s.name}'),
            agent: s,
            models: scope.c.subagentModels,
            loading: scope.c.subagentModelsLoading,
            onChange: (sel) async {
              final err = await hook(s, sel);
              if (err == null) {
                scope.c.update(
                  (c) => c.subagents = [
                    for (final k in c.subagents) k == s ? k.withOverride(sel) : k,
                  ],
                );
              }
              return err;
            },
          ),
        ],
      );
    }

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
        _subagentList(scope, l, user, builtIn, plugin, row),
      ],
    );
  }

  Widget _subagentList(
    SectionScope scope,
    ReevL10n l,
    List<SubagentItem> user,
    List<SubagentItem> builtIn,
    List<SubagentItem> plugin,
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
      formBuilder: scope.c.onSubagentSave == null
          ? null
          : (context, item, close) => SubagentForm(
                scope: scope,
                initial: item,
                onClose: close,
                onSave: (next) async {
                  final err = await scope.c.onSubagentSave!(item, next);
                  if (err == null) close();
                  return err;
                },
                onDelete: item == null || scope.c.onSubagentDelete == null
                    ? null
                    : () async {
                        final err = await scope.c.onSubagentDelete!(item);
                        if (err == null) close();
                        return err;
                      },
              ),
      rowBuilder: (context, s) => row(s, toggle: true),
      extraGroups: (q) {
        final b = [
          for (final s in builtIn)
            if (q.isEmpty || s.name.toLowerCase().contains(q)) s,
        ];
        final pl = [
          for (final s in plugin)
            if (q.isEmpty ||
                s.name.toLowerCase().contains(q) ||
                (s.description ?? '').toLowerCase().contains(q))
              s,
        ];
        return [
          if (b.isNotEmpty)
            SettingsResourceGroup(
              title: l.settingsSubagentsGroupBuiltIn,
              count: b.length,
              children: [for (final s in b) row(s, toggle: false)],
            ),
          for (final g in _byPlugin(pl))
            SettingsResourceGroup(
              title: g.$1,
              count: g.$2.length,
              children: [for (final s in g.$2) row(s, toggle: false)],
            ),
        ];
      },
    );
  }
}
