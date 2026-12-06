import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../shell/host_services.dart';
import '../shell/marketplace_hub.dart';

enum _Segment { public, community, personal }

/// Plugin Marketplace (reference settings/PluginStorePage + ListView):
/// Public | Community | Personal pills, search, category groups (Personal:
/// per marketplace) of cards with Install / Installed / Update, and a detail
/// sheet. Data and actions come from the hub plugins channel.
class MarketplaceScreen extends ConsumerStatefulWidget {
  const MarketplaceScreen({super.key});
  @override
  ConsumerState<MarketplaceScreen> createState() => _MarketplaceScreenState();
}

class _MarketplaceScreenState extends ConsumerState<MarketplaceScreen> {
  _Segment _seg = _Segment.public;
  String _q = '';
  final _qc = TextEditingController();

  @override
  void dispose() {
    _qc.dispose();
    super.dispose();
  }

  final _busy = <String>{};
  String? _error;

  Future<void> _act(StorePlugin p, String cmd, Map<String, dynamic> args) async {
    setState(() {
      _busy.add(p.id);
      _error = null;
    });
    final err = await pluginAction(ref.read(hostRpcProvider), cmd, args);
    ref.invalidate(pluginStoreProvider);
    try {
      await ref.read(pluginStoreProvider.future);
    } catch (_) {}
    if (!mounted) return;
    setState(() {
      _busy.remove(p.id);
      _error = err == null ? null : p.displayName;
    });
  }

  Future<void> _install(StorePlugin p) => _act(p, 'installPlugin',
      {'pluginName': p.name, 'marketplace': p.marketplace, 'scope': 'user'});
  Future<void> _update(StorePlugin p) => _act(p, 'updatePlugin', {'pluginId': p.id});
  Future<void> _uninstall(StorePlugin p) =>
      _act(p, 'uninstallPlugin', {'pluginId': p.id, 'removeCache': true});

  Future<void> _toggle(StorePlugin p, bool on) =>
      _act(p, 'setPluginEnabled', {'pluginId': p.id, 'enabled': on});

  _Segment _segmentOf(StorePlugin p) => !p.official
      ? _Segment.personal
      : (p.community ? _Segment.community : _Segment.public);

  String _categoryLabel(dynamic r, String c) => switch (c) {
        'developer-tools' => r.settingsPluginsStoreCategoryDeveloperTools,
        'productivity' => r.settingsPluginsStoreCategoryProductivity,
        'utilities' => r.settingsPluginsStoreCategoryUtilities,
        'legal' => r.settingsPluginsStoreCategoryLegal,
        'finance' => r.settingsPluginsStoreCategoryFinance,
        'template' => r.settingsPluginsStoreCategoryTemplate,
        '' || 'other' => r.settingsPluginsStoreCategoryOther,
        _ => c,
      };

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final c = context.colors;
    final t = context.typography;
    final async = ref.watch(pluginStoreProvider);
    final data = async.valueOrNull;
    final loading = async.isLoading && data == null;
    final kw = _q.trim().toLowerCase();
    final inSeg = [
      for (final p in data?.items ?? const <StorePlugin>[])
        if (_segmentOf(p) == _seg) p,
    ];

    Widget pill(String label, _Segment s) => Semantics(
          button: true,
          selected: _seg == s,
          child: InkWell(
            borderRadius: BorderRadius.circular(999),
            onTap: () => setState(() => _seg = s),
            child: Container(
              constraints: const BoxConstraints(minHeight: 48),
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 14),
              child: Center(widthFactor: 1, child: Container(
                padding: const EdgeInsetsDirectional.symmetric(horizontal: 12, vertical: 6),
                decoration: BoxDecoration(
                  color: _seg == s ? c.selected : null,
                  borderRadius: BorderRadius.circular(999),
                ),
                child: Text(label,
                    style: t.base.copyWith(
                        color: _seg == s ? c.foreground : c.foregroundSubtle,
                        fontWeight: FontWeight.w500)),
              )),
            ),
          ),
        );

    // One flat, typed row list so the ListView builds only the cards that are
    // on screen: a section contributes a title row, a divider row and one row
    // per plugin, and _card runs inside itemBuilder for the visible index only.
    // Before this the cards were materialised into a widget list up front and
    // the builder indexed that list, so only layout and paint were lazy - the
    // comment claiming otherwise was wrong.
    final rows = <_StoreRow>[];
    void section(String title, List<StorePlugin> items) {
      rows.add(_StoreRow.section(title));
      rows.add(const _StoreRow.divider());
      for (final p in items) {
        rows.add(_StoreRow.plugin(p));
      }
    }

    rows.addAll([
      _StoreRow.widget(Wrap(children: [
        pill(r.settingsPluginsStoreSegmentPublic, _Segment.public),
        pill(r.settingsPluginsStoreSegmentCommunity, _Segment.community),
        pill(r.settingsPluginsStoreSegmentPersonal, _Segment.personal),
      ])),
      _StoreRow.widget(const SizedBox(height: 4)),
      _StoreRow.widget(TextField(
        controller: _qc,
        onChanged: (v) => setState(() => _q = v),
        style: t.base.copyWith(color: c.foreground),
        decoration: InputDecoration(
          isDense: true,
          filled: true,
          fillColor: c.input,
          hintText: r.settingsPluginsStoreSearchPlaceholder,
          hintStyle: t.base.copyWith(color: c.foregroundSubtle),
          prefixIcon: Icon(Icons.search, color: c.foregroundSubtle),
          contentPadding: const EdgeInsets.symmetric(vertical: 14),
          border: OutlineInputBorder(
              borderRadius: context.shape.lgRadius,
              borderSide: BorderSide(color: c.inputBorder)),
          enabledBorder: OutlineInputBorder(
              borderRadius: context.shape.lgRadius,
              borderSide: BorderSide(color: c.inputBorder)),
        ),
      )),
      if (_error != null)
        _StoreRow.widget(Padding(
          padding: const EdgeInsets.only(top: 8),
          child: Text(r.settingsPluginsToggleFailed(_error!),
              style: t.base.copyWith(color: c.destructive)),
        )),
    ]);

    if (loading) {
      rows.add(_StoreRow.widget(const Padding(
          padding: EdgeInsets.all(32), child: Center(child: CircularProgressIndicator()))));
    } else if (async.hasError) {
      rows.add(_StoreRow.widget(Padding(
        padding: const EdgeInsets.all(24),
        child: Column(children: [
          Text(r.settingsPluginsToggleFailed(''),
              textAlign: TextAlign.center, style: t.base.copyWith(color: c.foregroundSubtle)),
          const SizedBox(height: 12),
          TextButton(
              onPressed: () => ref.invalidate(pluginStoreProvider),
              child: Text(r.commonRetry)),
        ]),
      )));
    } else if (kw.isNotEmpty) {
      final res = [
        for (final p in inSeg)
          if (p.displayName.toLowerCase().contains(kw) ||
              p.name.toLowerCase().contains(kw) ||
              p.description.toLowerCase().contains(kw))
            p,
      ]..sort((a, b) => a.displayName.compareTo(b.displayName));
      if (res.isEmpty) {
        rows.add(_StoreRow.widget(_note(r.settingsPluginsStoreSearchEmpty)));
      } else {
        section(r.settingsPluginsStoreSearchResults(res.length), res);
      }
    } else if (inSeg.isEmpty) {
      rows.add(_StoreRow.widget(_note(_seg == _Segment.community
          ? r.settingsPluginsStoreCommunityEmpty
          : _seg == _Segment.personal
              ? r.settingsPluginsStorePersonalEmpty
              : (data?.hasSources ?? false)
                  ? r.settingsPluginPluginsEmptyInstalledTitle
                  : r.settingsPluginsStoreSourcesEmpty)));
    } else {
      final groups = <String, List<StorePlugin>>{};
      for (final p in inSeg) {
        groups.putIfAbsent(_seg == _Segment.personal ? p.marketplace : p.category, () => []).add(p);
      }
      final keys = groups.keys.toList()
        ..sort((a, b) {
          if (_seg == _Segment.personal) return a.compareTo(b);
          int rank(String k) => k.isEmpty || k == 'other' ? 1 : 0;
          final d = rank(a) - rank(b);
          return d != 0 ? d : a.compareTo(b);
        });
      for (final k in keys) {
        final items = groups[k]!..sort((a, b) => a.displayName.compareTo(b.displayName));
        section(_seg == _Segment.personal ? k : _categoryLabel(r, k), items);
      }
    }

    return Scaffold(
      backgroundColor: c.background,
      appBar: AppBar(
        title: Text(r.settingsPluginsTitle),
        actions: [
          IconButton(
            tooltip: r.settingsPluginsStoreSourcesTitle,
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
            icon: const Icon(Icons.dns_outlined),
            onPressed: _sources,
          ),
          IconButton(
            tooltip: r.settingsPluginsRefresh,
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
            icon: const Icon(Icons.refresh),
            onPressed: () => ref.invalidate(pluginStoreProvider),
          ),
        ],
      ),
      body: SafeArea(
        child: ListView.builder(
          padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
          itemCount: rows.length,
          itemBuilder: (context, i) {
            final row = rows[i];
            switch (row.kind) {
              case _RowKind.widget:
                return row.widget!;
              case _RowKind.section:
                return Padding(
                  padding: const EdgeInsets.only(top: 16, bottom: 8),
                  child: Text(row.title!,
                      style: t.lg.copyWith(
                          color: c.foreground, fontWeight: FontWeight.w600)),
                );
              case _RowKind.divider:
                return Divider(
                    height: 1, color: c.border.withValues(alpha: 0.6));
              case _RowKind.plugin:
                return _card(context, row.plugin!);
            }
          },
        ),
      ),
    );
  }

  Widget _note(String s) => Padding(
        padding: const EdgeInsets.symmetric(vertical: 32),
        child: Text(s,
            textAlign: TextAlign.center,
            style: context.typography.base.copyWith(color: context.colors.foregroundSubtle)),
      );

  Widget _action(BuildContext context, StorePlugin p) {
    final r = context.r;
    final c = context.colors;
    final t = context.typography;
    if (_busy.contains(p.id)) {
      return const SizedBox(
          width: 48, height: 48, child: Center(child: SizedBox(width: 20, height: 20, child: CircularProgressIndicator(strokeWidth: 2))));
    }
    Widget btn(String label, VoidCallback f, {bool primary = false}) => InkWell(
          borderRadius: BorderRadius.circular(999),
          onTap: f,
          child: Container(
            constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
            alignment: Alignment.center,
            padding: const EdgeInsetsDirectional.symmetric(horizontal: 4),
            child: Container(
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 14, vertical: 6),
              decoration: BoxDecoration(
                color: primary ? c.foreground : c.card,
                borderRadius: BorderRadius.circular(999),
                border: primary ? null : Border.all(color: c.border),
              ),
              child: Text(label,
                  style: t.base.copyWith(
                      color: primary ? c.background : c.foreground,
                      fontWeight: FontWeight.w500)),
            ),
          ),
        );
    if (!p.installed) return btn(r.settingsPluginsStoreInstall, () => _install(p), primary: true);
    if (p.updatePending) return btn(r.settingsPluginsDetailUpdate, () => _update(p), primary: true);
    return Row(mainAxisSize: MainAxisSize.min, children: [
      Icon(Icons.check, size: 18, color: c.foregroundSubtle),
      const SizedBox(width: 4),
      Text(r.settingsPluginPluginsInstalled, style: t.sm.copyWith(color: c.foregroundSubtle)),
    ]);
  }

  Widget _card(BuildContext context, StorePlugin p) {
    final c = context.colors;
    final t = context.typography;
    return InkWell(
      onTap: () => _detail(p),
      child: Container(
        constraints: const BoxConstraints(minHeight: 72),
        padding: const EdgeInsets.symmetric(vertical: 10),
        decoration: BoxDecoration(
            border: Border(bottom: BorderSide(color: c.border.withValues(alpha: 0.4)))),
        child: Row(children: [
          Container(
            width: 40,
            height: 40,
            alignment: Alignment.center,
            decoration: BoxDecoration(color: c.card, borderRadius: BorderRadius.circular(10),
                border: Border.all(color: c.border.withValues(alpha: 0.6))),
            child: Text(p.displayName.isEmpty ? '?' : p.displayName.characters.first.toUpperCase(),
                style: t.base.copyWith(color: c.foreground, fontWeight: FontWeight.w600)),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(p.displayName,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.base.copyWith(color: c.foreground, fontWeight: FontWeight.w500)),
              if (p.description.isNotEmpty)
                Text(p.description,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: t.sm.copyWith(color: c.foregroundSubtle)),
            ]),
          ),
          const SizedBox(width: 8),
          _action(context, p),
        ]),
      ),
    );
  }

  void _detail(StorePlugin p) {
    final r = context.r;
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      backgroundColor: context.colors.background,
      builder: (ctx) => Consumer(builder: (ctx, ref, _) {
        final c = ctx.colors;
        final t = ctx.typography;
        final cur = ref.watch(pluginStoreProvider).valueOrNull?.items
                .where((x) => x.id == p.id)
                .firstOrNull ??
            p;
        Widget info(String k, String v) => v.isEmpty
            ? const SizedBox.shrink()
            : Padding(
                padding: const EdgeInsets.symmetric(vertical: 6),
                child: Row(children: [
                  Expanded(child: Text(k, style: t.base.copyWith(color: c.foregroundSubtle))),
                  Flexible(child: Text(v, style: t.base.copyWith(color: c.foreground))),
                ]),
              );
        return SingleChildScrollView(
          padding: const EdgeInsets.all(20),
          child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Text(cur.displayName,
                style: t.lg.copyWith(color: c.foreground, fontWeight: FontWeight.w600)),
            const SizedBox(height: 8),
            if (cur.description.isNotEmpty)
              Text(cur.description, style: t.base.copyWith(color: c.foreground)),
            if (cur.paid) ...[
              const SizedBox(height: 8),
              Text(r.settingsPluginsStoreRequiresPaidPlan,
                  style: t.sm.copyWith(color: c.foregroundSubtle)),
            ],
            const SizedBox(height: 16),
            Row(children: [
              _action(ctx, cur),
              if (cur.installed && !_busy.contains(cur.id))
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 8),
                  child: TextButton(
                    onPressed: () {
                      Navigator.of(ctx).pop();
                      _uninstall(cur);
                    },
                    child: Text(r.settingsPluginsInstalledMarketplaceUninstall),
                  ),
                ),
            ]),
            if (cur.installed)
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(cur.enabled ? r.settingsPluginsDetailEnabled : r.settingsPluginsDetailDisabled,
                    style: t.base.copyWith(color: c.foreground)),
                value: cur.enabled,
                onChanged: _busy.contains(cur.id) ? null : (v) => _toggle(cur, v),
              ),
            const SizedBox(height: 16),
            Text(r.settingsPluginsStoreInfoTitle,
                style: t.base.copyWith(color: c.foreground, fontWeight: FontWeight.w600)),
            info(r.settingsPluginsStoreInfoDeveloper, cur.author),
            info(r.settingsPluginsStoreInfoCategory,
                cur.category.isEmpty ? '' : _categoryLabel(r, cur.category)),
            info(r.settingsPluginsStoreInfoVersion, cur.version),
          ]),
        );
      }),
    );
  }

  Future<String?> _mkAction(String cmd, Map<String, dynamic> args) async {
    final err = await pluginAction(ref.read(hostRpcProvider), cmd, args);
    ref.invalidate(pluginStoreProvider);
    try {
      await ref.read(pluginStoreProvider.future);
    } catch (_) {}
    return err;
  }

  void _sources() {
    final r = context.r;
    final ctl = TextEditingController();
    var busy = false;
    var failed = false;
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      useSafeArea: true,
      backgroundColor: context.colors.background,
      builder: (ctx) => StatefulBuilder(builder: (ctx, setS) => Consumer(builder: (ctx, ref, _) {
        final c = ctx.colors;
        final t = ctx.typography;
        final list = ref.watch(pluginStoreProvider).valueOrNull?.marketplaces ?? const <StoreMarketplace>[];
        Future<void> run(String cmd, Map<String, dynamic> a) async {
          setS(() {
            busy = true;
            failed = false;
          });
          final err = await _mkAction(cmd, a);
          if (ctx.mounted) {
            setS(() {
              busy = false;
              failed = err != null;
              if (err == null && cmd == 'addPluginMarketplace') ctl.clear();
            });
          }
        }

        return Padding(
          padding: EdgeInsets.only(bottom: MediaQuery.of(ctx).viewInsets.bottom),
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              Text(r.settingsPluginsStoreSourcesTitle,
                  style: t.lg.copyWith(color: c.foreground, fontWeight: FontWeight.w600)),
              const SizedBox(height: 12),
              if (list.isEmpty)
                Text(r.settingsPluginsStoreSourcesEmpty,
                    style: t.base.copyWith(color: c.foregroundSubtle)),
              for (final m in list)
                Container(
                  constraints: const BoxConstraints(minHeight: 56),
                  child: Row(children: [
                    Expanded(
                      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                        Text(m.official ? '${m.name} · ${r.settingsPluginsMarketplacesOfficial}' : m.name,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: t.base.copyWith(color: c.foreground, fontWeight: FontWeight.w500)),
                        if (m.refreshFailed || m.lastUpdated != null)
                          Text(
                              m.refreshFailed
                                  ? r.settingsPluginsStoreSourcesRefreshFailed(m.lastUpdated ?? '')
                                  : r.settingsPluginsStoreSourcesLastUpdated(m.lastUpdated!),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: t.sm.copyWith(
                                  color: m.refreshFailed ? c.destructive : c.foregroundSubtle)),
                      ]),
                    ),
                    IconButton(
                      tooltip: r.settingsPluginsStoreSourcesUpdate,
                      constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                      icon: const Icon(Icons.refresh),
                      onPressed: busy ? null : () => run('updatePluginMarketplace', {'marketplace': m.id}),
                    ),
                    if (!m.official)
                      IconButton(
                        tooltip: r.settingsPluginsStoreSourcesRemove,
                        constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
                        icon: const Icon(Icons.delete_outline),
                        onPressed: busy ? null : () => run('removePluginMarketplace', {'marketplace': m.id}),
                      ),
                  ]),
                ),
              const SizedBox(height: 12),
              TextField(
                controller: ctl,
                enabled: !busy,
                style: t.base.copyWith(color: c.foreground),
                decoration: InputDecoration(
                  isDense: true,
                  filled: true,
                  fillColor: c.input,
                  hintText: r.settingsPluginsMarketplacesSource,
                  hintStyle: t.base.copyWith(color: c.foregroundSubtle),
                  border: OutlineInputBorder(
                      borderRadius: ctx.shape.lgRadius,
                      borderSide: BorderSide(color: c.inputBorder)),
                ),
              ),
              if (failed)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: Text(r.commonRetry, style: t.sm.copyWith(color: c.destructive)),
                ),
              const SizedBox(height: 8),
              Align(
                alignment: AlignmentDirectional.centerEnd,
                child: FilledButton(
                  style: FilledButton.styleFrom(minimumSize: const Size(48, 48)),
                  onPressed: busy
                      ? null
                      : () {
                          final v = ctl.text.trim();
                          if (v.isNotEmpty) run('addPluginMarketplace', {'source': v});
                        },
                  child: Text(r.settingsPluginsMarketplacesAdd),
                ),
              ),
            ]),
          ),
        );
      })),
    );
  }
}

/// One row of the marketplace list. Flattened so the ListView can build rows
/// lazily; a section title, a divider and a plugin card are rows like any
/// other, and the card widget is only created when its row is built.
enum _RowKind { widget, section, divider, plugin }

class _StoreRow {
  const _StoreRow.widget(this.widget)
      : kind = _RowKind.widget,
        title = null,
        plugin = null;
  const _StoreRow.section(this.title)
      : kind = _RowKind.section,
        widget = null,
        plugin = null;
  const _StoreRow.divider()
      : kind = _RowKind.divider,
        widget = null,
        title = null,
        plugin = null;
  const _StoreRow.plugin(this.plugin)
      : kind = _RowKind.plugin,
        widget = null,
        title = null;

  final _RowKind kind;

  /// A fixed row (the pills, the search field, a loading or error note).
  final Widget? widget;

  /// A category or search-result heading.
  final String? title;

  /// The plugin this row renders as a card.
  final StorePlugin? plugin;
}
