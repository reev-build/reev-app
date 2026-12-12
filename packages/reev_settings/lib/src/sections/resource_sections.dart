import 'dart:convert';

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

class CommandsSection extends StatefulWidget {
  const CommandsSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<CommandsSection> createState() => _CommandsSectionState();
}

class _CommandsSectionState extends State<CommandsSection> {
  final _q = TextEditingController();
  bool _formOpen = false;
  CommandItem? _editing;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  void _open(CommandItem? item) => setState(() {
    _formOpen = true;
    _editing = item;
  });
  void _close() => setState(() {
    _formOpen = false;
    _editing = null;
  });

  Widget _form(BuildContext context) {
    final c = widget.scope.c;
    final item = _editing;
    return CommandForm(
      scope: widget.scope,
      initial: item == null
          ? null
          : CommandFormValue(
              name: item.name,
              description: item.description ?? '',
              argumentHint: item.argumentHint,
              prompt: item.prompt,
              workspace: item.scopeIsWorkspace,
            ),
      onClose: _close,
      onSave: (v) async {
        final next = CommandItem(
          name: v.name,
          description: v.description.isEmpty ? null : v.description,
          argumentHint: v.argumentHint,
          prompt: v.prompt,
          scopeIsWorkspace: v.workspace,
          scope: v.workspace ? 'workspace' : 'user',
          enabled: item?.enabled ?? true,
          filePath: item?.filePath ?? '',
        );
        final save = c.onCommandSave;
        final err = save == null
            ? 'fault.service.unavailable'
            : await save(item, next);
        if (err == null) _close();
        return err;
      },
      onDelete: item == null || c.onCommandDelete == null
          ? null
          : () async {
              final err = await c.onCommandDelete!(item);
              if (err == null) _close();
              return err;
            },
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = widget.scope.c;
    if (_formOpen) return _form(context);
    final writable = c.onCommandSave != null;
    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final q = _q.text.trim().toLowerCase();
        final shown = [
          for (final i in c.commands)
            if (q.isEmpty ||
                i.name.toLowerCase().contains(q) ||
                (i.description ?? '').toLowerCase().contains(q))
              i,
        ];
        return SectionStack(
          gap: 16,
          children: [
            ResourceSectionHeader(
              description: l.settingsCommandsDescription,
              actions: SettingsResourceHeaderActions(
                onNew: writable ? () => _open(null) : null,
                newLabel: l.settingsCommandsAddNew,
              ),
            ),
            SettingsSearchField(
              controller: _q,
              hint: l.settingsCommandsSearchPlaceholder,
              clearLabel: l.settingsSearchClear,
            ),
            if (c.commandsLoad.phase != LoadPhase.ready)
              SettingsLoadStateBody(load: c.commandsLoad)
            else if (c.commands.isEmpty)
              SettingsEmpty(
                icon: Icons.terminal,
                title: l.settingsPluginCommandsEmptyInstalledTitle,
                body: l.settingsPluginCommandsEmptyInstalledDescription,
              )
            else if (shown.isEmpty)
              SettingsEmpty(
                icon: Icons.search_off,
                title: l.settingsPluginCommandsSearchEmpty,
              )
            else
              SettingsResourceGroup(
                title: l.settingsPluginCommandsInstalled,
                count: shown.length,
                children: [
                  for (final i in shown) _row(context, i, writable),
                ],
              ),
          ],
        );
      },
    );
  }

  /// Badge text for a non-user command. A plugin row shows the plugin's name; a plugin row without one
  /// shows the localised "Plugin" label. Never the raw scope: a row's scope may carry the plugin identity
  /// (`plugin:<pluginId>`, the same form skills rows arrive in), and an internal identifier must not reach
  /// the screen the first time the data is shaped differently from what we expect today. Non-plugin scopes
  /// keep their short scope word.
  String _commandBadge(CommandItem i, String pluginLabel) {
    if (!i.scope.startsWith('plugin')) return i.scope;
    final n = i.pluginName;
    return (n == null || n.isEmpty) ? pluginLabel : n;
  }

  Widget _row(BuildContext context, CommandItem i, bool writable) {
    final l = widget.scope.l;
    final c = widget.scope.c;
    final canEdit = writable && i.editable;
    return SettingsResourceRow(
      title: i.argumentHint.isEmpty
          ? '/${i.name}'
          : '/${i.name} ${i.argumentHint}',
      subtitle: i.description ?? l.settingsCommandsNoDescription,
      onTap: canEdit ? () => _open(i) : null,
      badges: [
        if (i.scopeIsWorkspace)
          _scopeBadge(widget.scope, workspace: true)
        else if (i.scope != 'user')
          SettingsBadge(_commandBadge(i, l.settingsSkillsScopePlugin)),
      ],
      trailing: c.onCommandToggle != null &&
              (i.scope == 'user' || i.scopeIsWorkspace) &&
              i.filePath.isNotEmpty
          ? SettingsSwitch(
              value: i.enabled,
              label: '/${i.name}',
              onChanged: (v) {
                c.update(
                  (s) => s.commands = [
                    for (final k in s.commands)
                      k == i ? k.copyWith(enabled: v) : k,
                  ],
                );
                c.onCommandToggle!(i, v);
              },
            )
          : (canEdit
              ? Icon(
                  Icons.chevron_right,
                  color: context.colors.foregroundSubtle,
                  textDirection: Directionality.of(context),
                )
              : null),
    );
  }
}

class HooksSection extends StatefulWidget {
  const HooksSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<HooksSection> createState() => _HooksSectionState();
}

class _HooksSectionState extends State<HooksSection> {
  final _q = TextEditingController();
  bool _formOpen = false;
  HookItem? _editing;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  void _open(HookItem? item) => setState(() {
    _formOpen = true;
    _editing = item;
  });
  void _close() => setState(() {
    _formOpen = false;
    _editing = null;
  });

  Widget _form(BuildContext context) {
    final c = widget.scope.c;
    final item = _editing;
    return HookForm(
      scope: widget.scope,
      initial: item == null
          ? null
          : HookFormValue(
              event: item.event,
              matcher: item.matcher,
              type: item.type,
              command: item.command,
              args: item.args.join('\n'),
              shell: item.shell,
              runAsync: item.runAsync,
              timeout: item.timeout == null ? '' : '${item.timeout}',
              statusMessage: item.statusMessage,
              customJson: item.custom == null
                  ? ''
                  : const JsonEncoder.withIndent('  ').convert(item.custom),
              workspace: item.scopeIsWorkspace,
              enabled: item.enabled,
            ),
      onClose: _close,
      onSave: (v) async {
        final next = HookItem(
          event: v.event,
          matcher: v.matcher,
          type: v.type,
          command: v.command,
          args: [
            for (final line in v.args.split('\n'))
              if (line.trim().isNotEmpty) line.trim(),
          ],
          shell: v.shell,
          runAsync: v.runAsync,
          timeout: int.tryParse(v.timeout),
          statusMessage: v.statusMessage,
          custom: v.customJson.isEmpty
              ? null
              : (jsonDecode(v.customJson) as Map).cast<String, Object?>(),
          scopeIsWorkspace: v.workspace,
          enabled: v.enabled,
          // Round-trip: keys the form does not edit survive the save.
          raw: item?.raw ?? const {},
        );
        final save = c.onHookSave;
        final err = save == null
            ? 'fault.service.unavailable'
            : await save(item, next);
        if (err == null) _close();
        return err;
      },
      onDelete: item == null || c.onHookDelete == null
          ? null
          : () async {
              final err = await c.onHookDelete!(item);
              if (err == null) _close();
              return err;
            },
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = widget.scope.c;
    if (_formOpen) return _form(context);
    final writable = c.onHookSave != null;
    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final q = _q.text.trim().toLowerCase();
        final shown = [
          for (final i in c.hooks)
            if (q.isEmpty ||
                i.event.toLowerCase().contains(q) ||
                i.command.toLowerCase().contains(q) ||
                i.matcher.toLowerCase().contains(q))
              i,
        ];
        return SectionStack(
          gap: 16,
          children: [
            ResourceSectionHeader(
              description: l.settingsHooksDescription,
              actions: SettingsResourceHeaderActions(
                onNew: writable ? () => _open(null) : null,
                newLabel: l.settingsHooksAdd,
              ),
            ),
            SettingsSearchField(
              controller: _q,
              hint: l.settingsHooksSearchPlaceholder,
              clearLabel: l.settingsSearchClear,
            ),
            if (c.hookTrustLoad.phase == LoadPhase.error)
              SettingsLoadStateBody(load: c.hookTrustLoad)
            else if (c.workspaceHookTrust.isNotEmpty)
              _trustCard(context),
            if (c.hooksLoad.phase != LoadPhase.ready)
              SettingsLoadStateBody(load: c.hooksLoad)
            else if (c.hooks.isEmpty)
              SettingsEmpty(
                icon: Icons.anchor,
                title: l.settingsPluginHooksEmptyInstalledTitle,
                body: l.settingsPluginHooksEmptyInstalledDescription,
              )
            else if (shown.isEmpty)
              SettingsEmpty(
                icon: Icons.search_off,
                title: l.settingsHooksSearchEmpty,
              )
            else
              SettingsResourceGroup(
                title: l.settingsHooksGroupConfigured,
                count: shown.length,
                children: [for (final i in shown) _row(context, i, writable)],
              ),
            Text(
              l.settingsHooksSessionSnapshot,
              style: context.typography.base.copyWith(
                color: context.colors.foregroundSubtle,
              ),
            ),
          ],
        );
      },
    );
  }

  /// Workspace hook trust (reference WorkspaceHookTrustNotice + the locked
  /// switch in HooksList): workspace hooks stay inert until their
  /// declaration digest is trusted here.
  Widget _trustCard(BuildContext context) {
    final l = widget.scope.l;
    final c = widget.scope.c;
    return SettingsGroupCard(
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: 18,
            vertical: 10,
          ),
          child: Text(
            l.settingsHooksReviewNotice,
            style: context.typography.sm.copyWith(
              color: context.colors.foregroundSubtle,
              height: 1.4,
            ),
          ),
        ),
        for (final t in c.workspaceHookTrust)
          SettingsRow(
            label: t.event.isEmpty ? t.digest : t.event,
            description: t.command,
            control: SettingsPillButton(
              label: t.trusted ? l.commonDelete : l.settingsHooksReviewTrust,
              primary: !t.trusted,
              onPressed: () async {
                if (t.trusted) {
                  await c.onHookTrustRevoke?.call(t);
                } else {
                  await c.onHookTrustGrant?.call(t);
                }
                await c.onHookTrustRefresh?.call();
              },
            ),
          ),
      ],
    );
  }

  Widget _row(BuildContext context, HookItem i, bool writable) {
    final c = widget.scope.c;
    final canEdit = writable;
    return SettingsResourceRow(
      title: i.event,
      subtitle: i.matcher.isEmpty ? i.command : '${i.matcher} · ${i.command}',
      onTap: canEdit ? () => _open(i) : null,
      badges: [
        if (i.scopeIsWorkspace) _scopeBadge(widget.scope, workspace: true),
      ],
      trailing: c.onHookToggle != null
          ? SettingsSwitch(
              value: i.enabled,
              label: i.event,
              onChanged: (v) async {
                final err = await c.onHookToggle!(i, v);
                if (err == null) {
                  c.update(
                    (s) => s.hooks = [
                      for (final k in s.hooks)
                        k == i ? k.copyWith(enabled: v) : k,
                    ],
                  );
                }
              },
            )
          : Icon(
              Icons.chevron_right,
              color: context.colors.foregroundSubtle,
            ),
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
    Widget plainRow(SubagentItem s, {required bool toggle}) {
      final badges = [
        SettingsBadge(
          s.toolsCount == null
              ? l.settingsSubagentsToolsAll
              : l.settingsSubagentsToolsCount(s.toolsCount!),
        ),
      ];
      if (!toggle) {
        return SettingsResourceRow(
          title: s.name,
          subtitle: s.description ?? l.settingsSubagentsNoDescription,
          badges: badges,
        );
      }
      return SubagentEnableRow(scope: scope, item: s, badges: badges);
    }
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

/// A user subagent's enable switch. The switch moves, the write goes out, and a
/// refusal puts it back where it was: a switch that stays on a value the hub
/// never took is the lie this row existed to tell. The message itself is the
/// caller's, shown the way the browser and computer-use switches show theirs -
/// a toast on a localized sentence, because the hub's reason is English prose
/// and this screen is drawn in Arabic too. Reference: `SubagentsSection.tsx`
/// `handleToggle`, which reports a failed `setEnabled` and re-reads the list so
/// the control lands back on the stored value.
class SubagentEnableRow extends StatefulWidget {
  const SubagentEnableRow({
    super.key,
    required this.scope,
    required this.item,
    required this.badges,
  });
  final SectionScope scope;
  final SubagentItem item;
  final List<Widget> badges;
  @override
  State<SubagentEnableRow> createState() => _SubagentEnableRowState();
}

class _SubagentEnableRowState extends State<SubagentEnableRow> {
  late bool _enabled = widget.item.enabled;
  bool _pending = false;

  @override
  void didUpdateWidget(SubagentEnableRow old) {
    super.didUpdateWidget(old);
    // A list reload is the truth, but a reload that lands while the write is
    // still out must not fight the answer that write is waiting for.
    if (old.item.enabled != widget.item.enabled && !_pending) {
      _enabled = widget.item.enabled;
    }
  }

  void _commit(bool v) {
    widget.scope.c.update(
      (c) => c.subagents = [
        for (final k in c.subagents)
          k == widget.item ? k.copyWith(enabled: v) : k,
      ],
    );
  }

  Future<void> _toggle(bool v) async {
    if (_pending) return;
    final hook = widget.scope.c.onSubagentToggle;
    final prev = _enabled;
    setState(() {
      _enabled = v;
      _pending = true;
    });
    if (hook == null) {
      // No hub channel: the controller is the only record (fixtures, demo).
      _commit(v);
      if (mounted) setState(() => _pending = false);
      return;
    }
    String? err;
    try {
      err = await hook(widget.item, v);
    } catch (e) {
      err = '$e';
    }
    if (!mounted) return;
    if (err == null) {
      _commit(v);
      setState(() => _pending = false);
    } else {
      setState(() {
        _pending = false;
        _enabled = prev; // the hub did not take it, so the switch must not say it did
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    return SettingsResourceRow(
      title: widget.item.name,
      subtitle: widget.item.description ?? l.settingsSubagentsNoDescription,
      badges: widget.badges,
      trailing: SettingsSwitch(
        value: _enabled,
        label: l.settingsSubagentsToggleAria(widget.item.name),
        onChanged: _pending ? null : _toggle,
      ),
    );
  }
}
