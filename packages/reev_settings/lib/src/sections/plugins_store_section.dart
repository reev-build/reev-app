import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Plugin marketplace store, ported to the reference standard (zcode
/// v4.0.0 PluginStorePage + PluginStoreListView + PluginStoreSourcesDialog
/// + PluginStoreDetailView), backed end to end by plugins/overview,
/// plugins/installPlugin and plugins/marketplace add/remove/update:
///
/// - Reached from the Plugins tab's "Browse plugins" action; a back
///   chevron returns to the installed list.
/// - Search + groups per marketplace (reference groups store items by
///   marketplace with the marketplace display name as the title).
/// - Cards reuse the management row structure (avatar tile, name,
///   version badge, 1-line description); installed items carry the
///   Installed strip, the rest carry a Get button. Get calls
///   plugins/installPlugin and only renders because that backend exists.
/// - Row tap opens the detail view (reference PluginStoreDetailView,
///   reduced): description, version, marketplace, Get/Installed.
/// - Sources action opens the marketplace sources sheet (reference
///   PluginStoreSourcesDialog): name, source, plugin count, refresh
///   failure warning, per-source refresh + remove (the official source
///   cannot be removed, matching the backend rule), plus the add form
///   (reference AddMarketplaceSourceDialog, reduced to the source field).
///
/// Cuts vs the reference (flagged to parent): featured row, public /
/// community segments, UI-plugin split, component preview in the detail
/// view (plugins/describe exists; deferred), try prompts, OAuth, paid
/// plan badges, drag-drop source add.
class PluginsStoreSection extends StatefulWidget {
  const PluginsStoreSection({super.key, required this.scope, this.onClose});
  final SectionScope scope;

  /// Returns to the installed list.
  final VoidCallback? onClose;

  @override
  State<PluginsStoreSection> createState() => _PluginsStoreSectionState();
}

class _PluginsStoreSectionState extends State<PluginsStoreSection> {
  final _q = TextEditingController();
  final _addSource = TextEditingController();
  bool _busy = false;
  StorePluginItem? _detail;
  String? _error;
  String? _reviewError;

  SettingsController get _c => widget.scope.c;

  @override
  void initState() {
    super.initState();
    // The review lists come from the host, once, when the page opens: a plugin
    // whose components are waiting has to be visible without the user knowing to
    // refresh, and there is nothing on this page that changes them silently.
    final refresh = _c.onPluginReviewRefresh;
    if (refresh != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) refresh();
      });
    }
  }

  @override
  void dispose() {
    _q.dispose();
    _addSource.dispose();
    super.dispose();
  }

  Future<void> _install(StorePluginItem item) async {
    final hook = _c.onPluginInstall;
    if (hook == null || _busy) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    final err = await hook(item);
    if (!mounted) return;
    setState(() {
      _busy = false;
      if (err != null) {
        _error = err;
      } else {
        _detail = null;
      }
    });
  }

  Future<void> _sources() async {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      builder: (ctx) {
        var error = _error;
        var busy = false;
        return StatefulBuilder(
          builder: (ctx, setSheet) {
            Future<void> run(Future<String?> Function()? hook, String what) async {
              if (hook == null || busy) return;
              setSheet(() {
                busy = true;
                error = null;
              });
              final err = await hook();
              setSheet(() {
                busy = false;
                if (err != null) error = err;
              });
              if (mounted) setState(() {});
            }

            return Padding(
              padding: EdgeInsets.only(
                left: 16,
                right: 16,
                top: 16,
                bottom: MediaQuery.of(ctx).viewInsets.bottom + 16,
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l.settingsPluginsStoreSourcesTitle,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 12),
                  if (_c.marketplaces.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 12),
                      child: Text(
                        l.settingsPluginsStoreSourcesEmpty,
                        style: t.base.copyWith(color: c.foregroundSubtle),
                      ),
                    )
                  else
                    for (final m in _c.marketplaces)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: Row(
                          children: [
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Row(
                                    children: [
                                      Flexible(
                                        child: Text(
                                          m.name,
                                          maxLines: 1,
                                          overflow: TextOverflow.ellipsis,
                                          style: t.base.copyWith(
                                            color: c.foreground,
                                            fontWeight: FontWeight.w500,
                                          ),
                                        ),
                                      ),
                                      if (m.official) ...[
                                        const SizedBox(width: 6),
                                        SettingsBadge(l.settingsPluginsMarketplacesOfficial),
                                      ],
                                    ],
                                  ),
                                  Text(
                                    l.settingsPluginsMarketplacesPlugins(m.pluginCount),
                                    style: t.sm.copyWith(color: c.foregroundSubtle),
                                  ),
                                  if (m.refreshFailed)
                                    Text(
                                      l.settingsPluginsStoreSourcesRefreshFailed(''),
                                      style: t.sm.copyWith(color: c.warning),
                                    ),
                                ],
                              ),
                            ),
                            IconButton(
                              tooltip: l.settingsPluginsStoreSourcesUpdate,
                              icon: Icon(Icons.refresh, size: 18, color: c.foregroundSubtle),
                              onPressed: busy
                                  ? null
                                  : () => run(
                                      () => _c.onMarketplaceRefresh!(m), 'refresh'),
                            ),
                            if (!m.official)
                              IconButton(
                                tooltip: l.settingsPluginsStoreSourcesRemove,
                                icon: Icon(Icons.delete_outline,
                                    size: 18, color: c.destructive),
                                onPressed: busy
                                    ? null
                                    : () => run(
                                        () => _c.onMarketplaceRemove!(m), 'remove'),
                              ),
                          ],
                        ),
                      ),
                  const Divider(height: 24),
                  TextField(
                    controller: _addSource,
                    decoration: InputDecoration(
                      hintText: l.settingsPluginsMarketplacesSource,
                      isDense: true,
                    ),
                  ),
                  const SizedBox(height: 8),
                  if (error != null)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 8),
                      child: Text(
                        error!,
                        style: t.sm.copyWith(color: c.destructive),
                      ),
                    ),
                  Align(
                    alignment: AlignmentDirectional.centerEnd,
                    child: SettingsPillButton(
                      label: l.settingsPluginsMarketplacesAdd,
                      primary: true,
                      onPressed: busy || _c.onMarketplaceAdd == null
                          ? null
                          : () => run(
                              () => _c.onMarketplaceAdd!(_addSource.text.trim()),
                              'add'),
                    ),
                  ),
                ],
              ),
            );
          },
        );
      },
    );
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final detail = _detail;
    if (detail != null) return _detailView(detail);

    final all = _c.availablePlugins;
    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) {
        final query = _q.text.trim().toLowerCase();
        bool matches(StorePluginItem i) =>
            query.isEmpty ||
            i.name.toLowerCase().contains(query) ||
            (i.description ?? '').toLowerCase().contains(query);
        final shown = all.where(matches).toList();
        final groups = <String, List<StorePluginItem>>{};
        for (final i in shown) {
          groups.putIfAbsent(i.marketplace, () => []).add(i);
        }
        final order = groups.keys.toList()
          ..sort((a, b) {
            final oa = _c.marketplaces.any((m) => m.id == a && m.official);
            final ob = _c.marketplaces.any((m) => m.id == b && m.official);
            if (oa != ob) return oa ? -1 : 1;
            return a.compareTo(b);
          });
        String title(String id) {
          for (final m in _c.marketplaces) {
            if (m.id == id) return m.name;
          }
          return id;
        }

        return SectionStack(
          gap: 16,
          children: [
            Row(
              children: [
                IconButton(
                  tooltip: l.commonBack,
                  icon: Icon(Icons.arrow_back, size: 20, color: c.foreground),
                  onPressed: widget.onClose,
                ),
                Expanded(
                  child: Text(
                    l.settingsPluginsStoreBrowseAll,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.lg.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                IconButton(
                  tooltip: l.settingsPluginsStoreSourcesTitle,
                  icon: Icon(Icons.dns_outlined, size: 20, color: c.foregroundSubtle),
                  onPressed: _sources,
                ),
                if (_c.onStoreRefresh != null)
                  IconButton(
                    tooltip: l.commonRefresh,
                    icon: Icon(Icons.refresh, size: 20, color: c.foregroundSubtle),
                    onPressed: _busy
                        ? null
                        : () async {
                            setState(() => _busy = true);
                            await _c.onStoreRefresh!();
                            if (mounted) setState(() => _busy = false);
                          },
                  ),
              ],
            ),
            ..._review(),
            SettingsSearchField(
              controller: _q,
              hint: l.settingsPluginsStoreSearchPlaceholder,
              clearLabel: l.settingsSearchClear,
            ),
            if (_error != null)
              Text(
                _error!,
                style: t.sm.copyWith(color: c.destructive),
              ),
            if (all.isEmpty)
              SettingsEmpty(
                icon: Icons.storefront_outlined,
                title: l.settingsPluginsStoreCommunityEmpty,
              )
            else if (shown.isEmpty)
              SettingsEmpty(
                icon: Icons.search_off,
                title: l.settingsPluginsStoreSearchEmpty,
              )
            else
              for (final g in order)
                SettingsResourceGroup(
                  title: title(g),
                  count: groups[g]!.length,
                  children: [for (final i in groups[g]!) _row(i)],
                ),
          ],
        );
      },
    );
  }

  Future<void> _allow(PluginReviewItem item, String kind, bool allow) async {
    final hook = _c.onPluginAllow;
    if (hook == null) return;
    setState(() => _reviewError = null);
    final err = await hook(item.id, kind, allow);
    if (!mounted) return;
    setState(() => _reviewError = err);
  }

  /// Plugin review: a plugin's hooks, MCP servers and scripts stay off until the
  /// user allows each kind (backend gate: host/plugin-review/*). Rendered only
  /// when the host wired the hooks, so an unwired build shows the store exactly
  /// as it did before this section existed.
  List<Widget> _review() {
    final c = context.colors;
    final t = context.typography;
    final pending = _c.pluginReviewPending;
    final allowed = _c.pluginReviewAllowed;
    final approvedIds = [
      for (final e in allowed.entries)
        if (e.value.isNotEmpty) e.key,
    ]..sort();
    if (pending.isEmpty && approvedIds.isEmpty && _reviewError == null) {
      return const [];
    }
    return [
      if (pending.isNotEmpty)
        SettingsResourceGroup(
          title: _ReviewCopy.awaiting,
          // Counts the rows, not the plugins: a plugin that ships hooks and MCP
          // gets two rows, and a header saying "2" above three rows is a count
          // the reader can see is wrong.
          count: [for (final p in pending) ...p.kinds].length,
          children: [
            for (final p in pending)
              for (final kind in p.kinds)
                SettingsResourceRow(
                  title: p.name,
                  subtitle: _ReviewCopy.pendingLine(p, kind),
                  badges: [SettingsBadge(_ReviewCopy.kindLabel(kind))],
                  trailing: switchControl(
                    _ReviewCopy.kindLabel(kind),
                    false,
                    (v) => _allow(p, kind, v),
                  ),
                ),
          ],
        ),
      if (approvedIds.isNotEmpty)
        SettingsResourceGroup(
          title: _ReviewCopy.approved,
          count: approvedIds.length,
          children: [
            for (final id in approvedIds)
              SettingsResourceRow(
                title: id.split('@').first,
                subtitle: _ReviewCopy.allowedKinds(allowed[id] ?? const {}),
                badges: [
                  SettingsStatusBadge(
                    tone: SettingsTone.muted,
                    label: _ReviewCopy.approved,
                  ),
                ],
              ),
          ],
        ),
      if (_reviewError != null)
        Text(_reviewError!, style: t.sm.copyWith(color: c.destructive)),
    ];
  }

  Widget _row(StorePluginItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    return SettingsResourceRow(
      title: item.name,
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
        if (item.installed)
          SettingsStatusBadge(
            tone: SettingsTone.muted,
            label: l.settingsPluginsStoreInstalledStrip,
          ),
      ],
      trailing: item.installed
          ? null
          : SettingsPillButton(
              label: _busy
                  ? l.settingsPluginsMarketplaceInstalling
                  : l.settingsPluginsMarketplaceGet,
              primary: true,
              onPressed: _busy || _c.onPluginInstall == null
                  ? null
                  : () => _install(item),
            ),
      onTap: () => setState(() => _detail = item),
    );
  }

  Widget _detailView(StorePluginItem item) {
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
            Text(value, style: t.base.copyWith(color: c.foregroundSubtle)),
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
                    SettingsBadge('⁦v${item.version}⁩'),
                  ],
                ],
              ),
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
                  field(l.settingsPluginsDetailSource, item.marketplace),
                  if (_error != null)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 12),
                      child: Text(
                        _error!,
                        style: t.sm.copyWith(color: c.destructive),
                      ),
                    ),
                  Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: item.installed
                        ? SettingsStatusBadge(
                            tone: SettingsTone.muted,
                            label: l.settingsPluginsStoreInstalledStrip,
                          )
                        : SettingsPillButton(
                            label: _busy
                                ? l.settingsPluginsMarketplaceInstalling
                                : l.settingsPluginsMarketplaceGet,
                            primary: true,
                            onPressed:
                                _busy || _c.onPluginInstall == null
                                    ? null
                                    : () => _install(item),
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

/// Copy for the plugin review surface. English literals on purpose: the l10n
/// catalogue is generated from ARB in another lane, so these five strings need
/// keys there (`settingsPluginsReviewAwaiting`, `settingsPluginsReviewApproved`,
/// `settingsPluginsReviewHooks`, `settingsPluginsReviewMcp`, `settingsPluginsReviewScripts`
/// plus the two counted lines) before Arabic can land. Keeping them in one class
/// means the swap is one edit here.
class _ReviewCopy {
  const _ReviewCopy._();
  static const awaiting = 'Awaiting review';
  static const approved = 'Approved';
  static const hooks = 'Hooks';
  static const mcp = 'MCP servers';
  static const scripts = 'Scripts';

  static String kindLabel(String kind) => switch (kind) {
    'hooks' => hooks,
    'mcp' => mcp,
    _ => scripts,
  };

  /// The line that makes the surface necessary: what this plugin would run, and
  /// that it is waiting on the user rather than running.
  static String pendingLine(PluginReviewItem p, String kind) {
    final names = switch (kind) {
      'hooks' => 'This plugin runs hooks, awaiting your review',
      'mcp' => p.mcpServers.length == 1
          ? 'This plugin ships 1 MCP server (${p.mcpServers.first}), awaiting your review'
          : 'This plugin ships ${p.mcpServers.length} MCP servers (${p.mcpServers.join(', ')}), awaiting your review',
      _ => p.scripts.length == 1
          ? 'This plugin ships 1 script (${p.scripts.first}), awaiting your review'
          : 'This plugin ships ${p.scripts.length} scripts, awaiting your review',
    };
    return '${p.id} · $names';
  }

  static String allowedKinds(Set<String> kinds) {
    final labels = [for (final k in ['hooks', 'mcp', 'scripts']) if (kinds.contains(k)) kindLabel(k)];
    return labels.isEmpty ? '' : 'Allowed: ${labels.join(', ')}';
  }
}
