import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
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
///   version, marketplace, scope, installedAt, root path, plus the
///   Update and Uninstall actions (uninstall confirms first).
/// - Empty state; search filters by name/description.
///
/// Cuts vs the reference (flagged to parent): built-in group (backend
/// reports "no builtin plugins are bundled in this build"), config
/// controls (configurePlugin exists; deferred), component groups in the
/// detail view (plugins/describe exists; deferred), workspace trust,
/// remote sync, paid-plan badge (no plan data on this path).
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

  void _toggle(PluginItem item, bool v) {
    _c.update(
      (s) => s.plugins = [
        for (final k in s.plugins)
          k == item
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
    _c.onPluginToggle?.call(item, v);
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
      setState(() => _detail = null);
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
        onChanged: (v) => _toggle(item, v),
      ),
      onTap: () => setState(() => _detail = item),
    );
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
              onPressed: () => setState(() => _detail = null),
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
              onChanged: (v) => _toggle(item, v),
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
      ],
    );
  }
}
