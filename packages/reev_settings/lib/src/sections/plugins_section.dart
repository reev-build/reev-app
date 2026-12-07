import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import '../widgets/plugin_component_groups.dart';
import 'common.dart';

/// Installed-plugins management, ported to the reference standard
/// (zcode v4.0.0 PluginsSection.tsx PluginList + PluginStoreCard
/// management mode + InstalledPluginDetailDialog):
///
/// - Installed group (title + count) with a refresh action; the store
///   entry ("Browse plugins") stays hidden until the marketplace page
///   lands (backend exists, page not built yet - flagged).
/// - Rows: size-10 rounded avatar tile with the extension icon, name +
///   version badge + update badge, single-line description, enable
///   Switch. Row tap opens the detail view.
/// - Detail view (reference detail dialog as a sub-page): description,
///   version, marketplace, scope, installedAt, root path, the component
///   groups plugins/describe reports (read when the detail opens, never on
///   the list path), plus the Update and Uninstall actions (uninstall
///   confirms first).
/// - Empty state; search filters by name/description.
///
/// Cuts vs the reference (flagged to parent): built-in group (backend
/// reports "no builtin plugins are bundled in this build"), config
/// controls (configurePlugin exists; deferred), workspace trust, remote
/// sync, paid-plan badge (no plan data on this path).
class PluginsListSection extends StatefulWidget {
  const PluginsListSection({super.key, required this.scope, this.onBrowseStore});
  final SectionScope scope;

  /// Opens the marketplace store page. Hidden when the hub has not
  /// answered with any marketplace data yet.
  final VoidCallback? onBrowseStore;

  @override
  State<PluginsListSection> createState() => _PluginsListSectionState();
}

class _PluginsListSectionState extends State<PluginsListSection> {
  final _q = TextEditingController();
  bool _busy = false;
  PluginItem? _detail;
  String? _error;

  /// Component groups of the open detail, null until plugins/describe answers.
  List<PluginComponentGroup>? _groups;
  String? _groupsError;

  /// Answers already paid for, by plugin id, so opening the same detail again costs nothing. The
  /// entry is dropped when the plugin is uninstalled.
  final _groupsByPlugin = <String, List<PluginComponentGroup>>{};

  /// Rows whose switch is waiting on the host. The switch is inert meanwhile,
  /// so a second tap cannot race the first.
  final _pending = <String>{};

  SettingsController get _c => widget.scope.c;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  Future<void> _refresh() async {
    final hook = _c.onPluginsRefresh;
    if (hook == null || _busy) return;
    setState(() => _busy = true);
    await hook();
    if (mounted) setState(() => _busy = false);
  }

  /// Writes one row's enabled flag, matched on identity rather than on the
  /// object: the optimistic write replaces the instance, so the object the row
  /// still holds would never match a second time.
  void _setEnabled(PluginItem item, bool v) {
    final key = item.id ?? item.name;
    _c.update(
      (s) => s.plugins = [
        for (final k in s.plugins)
          (k.id ?? k.name) == key
              ? PluginItem(
                  id: k.id,
                  name: k.name,
                  version: k.version,
                  description: k.description,
                  enabled: v,
                  updateTo: k.updateTo,
                  marketplace: k.marketplace,
                  scope: k.scope,
                  installedAt: k.installedAt,
                  installPath: k.installPath,
                )
              : k,
      ],
    );
  }

  /// Enable/disable. The switch moves at once, the way the reference's does,
  /// and goes back if the host refuses - carrying the host's own reason next to
  /// the row. A refusal reported as "service unavailable" is the app answering
  /// a question about which plugins are running with something that is not true.
  Future<void> _toggle(PluginItem item, bool v) async {
    final hook = _c.onPluginToggle;
    final key = item.id ?? item.name;
    if (hook == null || _pending.contains(key)) return;
    final was = item.enabled;
    setState(() {
      _pending.add(key);
      _error = null;
    });
    _setEnabled(item, v);
    final err = await hook(item, v);
    if (!mounted) return;
    setState(() {
      _pending.remove(key);
      if (err != null) {
        _error = err;
        _setEnabled(item, was);
      }
    });
  }

  Future<void> _uninstall(PluginItem item) async {
    final l = widget.scope.l;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsPluginsUninstallConfirmTitle(item.name)),
        content: Text(l.settingsPluginsUninstallConfirmDescription),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: Text(l.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(l.settingsPluginsUninstallConfirm),
          ),
        ],
      ),
    );
    if (ok != true) return;
    final hook = _c.onPluginUninstall;
    if (hook == null) return;
    final err = await hook(item);
    if (!mounted) return;
    if (err != null) {
      setState(() => _error = err);
    } else {
      _c.update(
        (s) => s.plugins = [
          for (final k in s.plugins)
            if (k != item) k,
        ],
      );
      _groupsByPlugin.remove(item.id ?? item.name);
      _closeDetail();
    }
  }

  Future<void> _update(PluginItem item) async {
    final hook = _c.onPluginUpdate;
    if (hook == null || _busy) return;
    setState(() => _busy = true);
    final err = await hook(item);
    if (!mounted) return;
    setState(() {
      _busy = false;
      if (err != null) _error = err;
    });
  }

  /// Opens one plugin's detail and reads its component groups (plugins/describe) the first time that
  /// plugin is opened.
  ///
  /// The overview carries no components and the host reads names and descriptions off the plugin root,
  /// so this is one call per opened plugin rather than a directory walk on the list path. The answer is
  /// cached by plugin id: a second open, or a rebuild while the detail is up (a toggle), spends
  /// nothing. A failed read is not cached, so reopening retries it.
  Future<void> _open(PluginItem item) async {
    final id = item.id ?? item.name;
    setState(() {
      _detail = item;
      _error = null;
      _groupsError = null;
      _groups = _groupsByPlugin[id];
    });
    if (_groups != null) return;
    final hook = _c.onPluginDescribe;
    if (hook == null) return;
    try {
      final groups = await hook(id);
      if (!mounted) return;
      _groupsByPlugin[id] = groups;
      if (_detail?.id == item.id && _detail?.name == item.name) {
        setState(() => _groups = groups);
      }
    } catch (e) {
      if (!mounted) return;
      if (_detail?.id == item.id && _detail?.name == item.name) {
        setState(() => _groupsError = '$e');
      }
    }
  }

  void _closeDetail() {
    setState(() {
      _detail = null;
      _groups = null;
      _groupsError = null;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final detail = _detail;
    if (detail != null) return _detailView(detail);
    final all = _c.plugins;

    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final query = _q.text.trim().toLowerCase();
        bool matches(PluginItem i) =>
            query.isEmpty ||
            i.name.toLowerCase().contains(query) ||
            (i.description ?? '').toLowerCase().contains(query);
        final shown = all.where(matches).toList();
        return SectionStack(
          gap: 16,
          children: [
            ResourceSectionHeader(
              description: l.settingsPluginsDescription,
              actions: SettingsResourceHeaderActions(
                onRefresh: _c.onPluginsRefresh == null || _busy ? null : _refresh,
                refreshing: _busy,
                onNew: widget.onBrowseStore,
                newLabel: l.settingsPluginPluginsBrowse,
              ),
            ),
            SettingsSearchField(
              controller: _q,
              hint: l.settingsPluginsSearchPlaceholder,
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
                icon: Icons.extension_outlined,
                title: l.settingsPluginPluginsEmptyInstalledTitle,
                body: l.settingsPluginPluginsEmptyInstalledDescription,
              )
            else if (shown.isEmpty)
              SettingsEmpty(
                icon: Icons.search_off,
                title: l.settingsPluginsStoreSearchEmpty,
              )
            else
              SettingsResourceGroup(
                title: l.settingsPluginPluginsInstalled,
                count: shown.length,
                children: [for (final i in shown) _row(i)],
              ),
          ],
        );
      },
    );
  }

  Widget _row(PluginItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    return SettingsResourceRow(
      title: item.name,
      // Reference: the description line stays empty (reserved height)
      // when the plugin has none, no placeholder label.
      subtitle: item.description ?? '',
      leading: Container(
        width: 40,
        height: 40,
        decoration: BoxDecoration(
          color: c.surface,
          borderRadius: BorderRadius.circular(10),
        ),
        child: Icon(Icons.extension, size: 18, color: c.foregroundSubtle),
      ),
      badges: [
        if (item.version.isNotEmpty) SettingsBadge('⁦v${item.version}⁩'),
        if (item.updateTo != null)
          SettingsStatusBadge(
            tone: SettingsTone.amber,
            label: l.settingsPluginsListUpdateAvailable,
          ),
      ],
      trailing: SettingsSwitch(
        value: item.enabled,
        label: item.name,
        onChanged: _pending.contains(item.id ?? item.name)
            ? null
            : (v) => _toggle(item, v),
      ),
      onTap: () => _open(item),
    );
  }

  /// The host's warnings that name this plugin. Severity "warning" only: the
  /// reference draws the same line (InstalledPluginManagement.tsx:136-137 @82a618d4), and
  /// an error is not a note beside a plugin that is working.
  List<PluginDiagnosticItem> _warnings(PluginItem item) {
    final key = item.id ?? item.name;
    return [
      for (final d in _c.pluginDiagnostics)
        if (d.pluginId == key && d.severity == 'warning') d,
    ];
  }

  /// Reference: InstalledPluginDetailDialog, as a sub-page (same pattern
  /// as the skills detail view). Empty fields are hidden.
  Widget _detailView(PluginItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;

    Widget field(String label, String? value) {
      if (value == null || value.isEmpty) return const SizedBox.shrink();
      return Padding(
        padding: const EdgeInsets.only(bottom: 16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              label,
              style: t.base.copyWith(
                color: c.foreground,
                fontWeight: FontWeight.w500,
              ),
            ),
            const SizedBox(height: 4),
            Text(
              value,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
          ],
        ),
      );
    }

    return SectionStack(
      gap: 16,
      children: [
        Row(
          children: [
            IconButton(
              tooltip: l.commonBack,
              icon: Icon(Icons.arrow_back, size: 20, color: c.foreground),
              onPressed: _closeDetail,
            ),
            Expanded(
              child: Row(
                children: [
                  Flexible(
                    child: Text(
                      item.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: t.lg.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  if (item.version.isNotEmpty) ...[
                    const SizedBox(width: 8),
                    SettingsBadge('\u2066v${item.version}\u2069'),
                  ],
                ],
              ),
            ),
            SettingsSwitch(
              value: item.enabled,
              label: item.name,
              onChanged: _pending.contains(item.id ?? item.name)
                  ? null
                  : (v) => _toggle(item, v),
            ),
          ],
        ),
        SettingsGroupCard(
          children: [
            Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  field(l.settingsPluginsDetailDescription, item.description),
                  field(
                    l.settingsPluginsDetailSource,
                    item.marketplace.isEmpty ? null : item.marketplace,
                  ),
                  field(
                    l.settingsScopeLabel,
                    item.scope == 'workspace'
                        ? l.settingsScopeWorkspace
                        : l.settingsScopeUser,
                  ),
                  field(l.settingsPluginsDetailInstalledAt, item.installedAt),
                  field(l.settingsPluginsDetailRootPath, item.installPath),
                  if (_error != null)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 12),
                      child: Text(
                        _error!,
                        style: t.sm.copyWith(color: c.destructive),
                      ),
                    ),
                  Row(
                    children: [
                      if (item.updateTo != null) ...[
                        SettingsPillButton(
                          label:
                              '${l.settingsPluginsDetailUpdate} ⁦v${item.updateTo}⁩',
                          primary: true,
                          onPressed: _busy ? null : () => _update(item),
                        ),
                        const SizedBox(width: 8),
                      ],
                      SettingsPillButton(
                        label: l.settingsPluginsDetailUninstall,
                        destructive: true,
                        onPressed: _busy ? null : () => _uninstall(item),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ),
        if (_groupsError != null)
          SettingsGroupCard(
            children: [
              Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      l.settingsPluginsDetailComponents,
                      style: t.sm.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 8),
                    Text(
                      _groupsError!,
                      style: t.sm.copyWith(color: c.destructive),
                    ),
                  ],
                ),
              ),
            ],
          )
        else if (_groups != null)
          SettingsGroupCard(
            children: [
              Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      l.settingsPluginsDetailComponents,
                      style: t.sm.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 8),
                    if (_groups!.isEmpty)
                      Text(
                        l.settingsPluginsDetailComponentsEmpty,
                        style: t.sm.copyWith(color: c.foregroundSubtle),
                      )
                    else
                      PluginComponentGroups(groups: _groups!),
                  ],
                ),
              ),
            ],
          ),
        if (_warnings(item).isNotEmpty)
          SettingsGroupCard(
            children: [
              Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      _PluginCopy.warnings,
                      style: t.sm.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 8),
                    for (final d in _warnings(item))
                      Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: Row(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Icon(
                              Icons.warning_amber_rounded,
                              size: 14,
                              color: c.warning,
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                d.message,
                                style: t.sm.copyWith(color: c.foreground),
                              ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
            ],
          ),
      ],
    );
  }
}

/// Copy for the detail's warnings section. English literal on purpose, the same
/// arrangement as _ReviewCopy in plugins_store_section.dart: the l10n catalogue
/// is generated from ARB in another lane, so `settingsPluginsDetailWarnings`
/// needs a key there before Arabic can land.
class _PluginCopy {
  static const warnings = 'Warnings';
}
