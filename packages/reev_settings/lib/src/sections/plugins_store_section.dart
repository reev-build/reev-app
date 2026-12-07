import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';
import 'plugin_store_parts.dart';

/// Plugin marketplace store, ported to the reference standard (zcode v4.0.0
/// `PluginStorePage` + `PluginStoreListView` + `PluginStoreCard` +
/// `PluginStoreDetailView` + `PluginStoreSourcesDialog`), backed end to end by
/// plugins/overview, plugins/installPlugin, plugins/setPluginEnabled,
/// plugins/uninstallPlugin, plugins/updatePlugin and plugins/marketplace
/// add/remove/update:
///
/// - Reached from the Plugins tab's "Browse plugins" action; a back chevron
///   returns to the installed list.
/// - Segments (Public / Community / Personal) with search on the same row, the
///   way the reference lays them out; the search only ever sees the segment the
///   reader is on.
/// - Public/Community: the Featured shelf first (the marketplace manifest's own
///   `featured` names, in its order), then one group per category in the
///   product's category order. A group longer than six cards collapses to six
///   with a "See A, B, and N more" row, and expands back with "Show less".
/// - Personal: one group per marketplace source, most recently refreshed first.
/// - Cards carry the listing avatar, display name, the paid-plan badge, the
///   update badge, the missing-source warning and one line of description. An
///   installed card carries Update and a "…" menu (enable/disable, uninstall);
///   an uninstalled one carries Install. The row opens the detail page.
/// - Detail: avatar, name with the paid-plan badge, Update / "…" / Try now (or
///   Install), description, the missing-source warning, the hero band (the
///   listing's banner at 80% over the theme gradient, an enlarge button that
///   opens it full-height, and the listing's example prompts as capsules that
///   start a task), and the Information block (developer, category, version,
///   website, privacy policy, terms of service - https only).
///
/// Still cut vs the reference, and why. These are decisions, not absences:
/// - The "App plugins" section and the plugin-UI capability block
///   (`PluginStorePage.tsx:812-820` and the `useMarketPluginUi` surfaces): they
///   are built from the component kinds a plugin ships, and `plugins/overview`
///   does not carry them for catalog entries (`plugins_agent.rs` `summary()`).
///   Drawing an empty section would claim a plugin ships no interface when we
///   simply did not ask. Needs a hub change first.
/// - Component groups on the detail page - MCP servers, skills, commands,
///   subagents, hooks (`PluginStoreDetailView.tsx:121-127`, built from
///   `item.info`): `plugins/describe` answers only for an installed plugin, so
///   a catalog entry cannot be described. Same hub change.
/// - The reference's "Manage installed" header action and its manage view
///   (`PluginStorePage.tsx:636-645`, `:657`): our Plugins tab is that view and
///   the store closes back onto it, so the button would duplicate a screen the
///   reader already has.
/// - Paid-plan gating at install, OAuth, config editing, remote sync,
///   marketplace drag-drop: not part of this page.
class PluginsStoreSection extends StatefulWidget {
  const PluginsStoreSection({super.key, required this.scope, this.onClose});
  final SectionScope scope;

  /// Returns to the installed list.
  final VoidCallback? onClose;

  @override
  State<PluginsStoreSection> createState() => _PluginsStoreSectionState();
}

/// The reference's three store segments (pluginStoreListing.ts:229).
enum StoreSegment { public, community, personal }

/// The marketplaces whose entries the Public/Community segments draw. The
/// reference's PUBLIC_STORE_MARKETPLACE_IDS holds the ZCode official id alone,
/// so the Claude Code official source is a personal source there even though it
/// ships with the app - and it is here too.
const _publicMarketplaces = {'zcode-official', 'zcode-plugins-official'};

/// Category order the reference sorts groups by (PLUGIN_STORE_CATEGORY_ORDER);
/// anything else sorts after these, `other` last.
const _categoryOrder = [
  'productivity',
  'developer-tools',
  'utilities',
  'finance',
  'legal',
  'template',
];

/// The reference shows six cards per group before it collapses.
const _visiblePerGroup = 6;

class _PluginsStoreSectionState extends State<PluginsStoreSection> {
  final _q = TextEditingController();
  final _addSource = TextEditingController();
  StoreSegment _seg = StoreSegment.public;
  String? _detailId;
  String? _error;
  String? _reviewError;

  /// Group keys the reader collapsed. Absent means expanded, which is the
  /// reference's default: a group nobody touched shows everything.
  final _collapsed = <String>{};

  /// Plugin ids with an operation in flight. Keyed by plugin, not by page, so
  /// installing one plugin leaves the others usable (the reference's
  /// activeOperations, judged per item).
  final _busy = <String>{};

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

  // ---------------------------------------------------------------- actions

  /// The installed-list row type, so the store's enable/disable, uninstall and
  /// update go through the same hooks the installed list uses. One path means
  /// one behaviour: a plugin disabled from the store is disabled exactly the
  /// way it is disabled from the list, and the same host answer comes back.
  PluginItem _asInstalled(StorePluginItem i) => PluginItem(
    id: i.id,
    name: i.name,
    version: i.version,
    description: i.description,
    enabled: i.enabled,
    updateTo: i.updateTo,
    marketplace: i.marketplace,
    installedAt: i.installedAt,
    listing: i.listing,
  );

  Future<void> _run(StorePluginItem item, Future<String?> Function() op) async {
    if (_busy.contains(item.id)) return;
    setState(() {
      _busy.add(item.id);
      _error = null;
    });
    final err = await op();
    if (!mounted) return;
    setState(() {
      _busy.remove(item.id);
      if (err != null) _error = err;
    });
  }

  Future<void> _install(StorePluginItem item) async {
    final hook = _c.onPluginInstall;
    if (hook == null) return;
    await _run(item, () => hook(item));
  }

  Future<void> _toggle(StorePluginItem item, bool enabled) async {
    final hook = _c.onPluginToggle;
    if (hook == null) return;
    await _run(item, () => hook(_asInstalled(item), enabled));
  }

  Future<void> _update(StorePluginItem item) async {
    final hook = _c.onPluginUpdate;
    if (hook == null) return;
    await _run(item, () => hook(_asInstalled(item)));
  }

  Future<void> _uninstall(StorePluginItem item) async {
    final hook = _c.onPluginUninstall;
    if (hook == null) return;
    final l = widget.scope.l;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l.settingsPluginsUninstallConfirmTitle(item.displayName)),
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
    await _run(item, () => hook(_asInstalled(item)));
    if (!mounted) return;
    if (_detailId == item.id) setState(() => _detailId = null);
  }

  /// Try now / an example prompt: the app glue turns this into a new task that
  /// references the plugin. Absent when the host wired no way to start one.
  void _try(StorePluginItem item, String prompt) =>
      _c.onPluginTry?.call(item, prompt);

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
            Future<void> run(
              Future<String?> Function()? hook,
              String what,
            ) async {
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
                                        SettingsBadge(
                                          l.settingsPluginsMarketplacesOfficial,
                                        ),
                                      ],
                                    ],
                                  ),
                                  Text(
                                    l.settingsPluginsMarketplacesPlugins(
                                      m.pluginCount,
                                    ),
                                    style: t.sm.copyWith(
                                      color: c.foregroundSubtle,
                                    ),
                                  ),
                                  if (m.refreshFailed)
                                    Text(
                                      l.settingsPluginsStoreSourcesRefreshFailed(
                                        '',
                                      ),
                                      style: t.sm.copyWith(color: c.warning),
                                    ),
                                ],
                              ),
                            ),
                            IconButton(
                              tooltip: l.settingsPluginsStoreSourcesUpdate,
                              icon: Icon(
                                Icons.refresh,
                                size: 18,
                                color: c.foregroundSubtle,
                              ),
                              onPressed: busy
                                  ? null
                                  : () => run(
                                      () => _c.onMarketplaceRefresh!(m),
                                      'refresh',
                                    ),
                            ),
                            if (!m.official)
                              IconButton(
                                tooltip: l.settingsPluginsStoreSourcesRemove,
                                icon: Icon(
                                  Icons.delete_outline,
                                  size: 18,
                                  color: c.destructive,
                                ),
                                onPressed: busy
                                    ? null
                                    : () => run(
                                        () => _c.onMarketplaceRemove!(m),
                                        'remove',
                                      ),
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
                              () =>
                                  _c.onMarketplaceAdd!(_addSource.text.trim()),
                              'add',
                            ),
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

  // ------------------------------------------------------------- projections

  List<StorePluginItem> _items() => buildStoreItems(
    available: _c.availablePlugins,
    installed: _c.plugins,
    marketplaces: _c.marketplaces,
    marketplaceAvailabilityKnown: _c.marketplaces.isNotEmpty,
  );

  StorePluginItem? _find(List<StorePluginItem> items, String? id) {
    if (id == null) return null;
    for (final i in items) {
      if (i.id == id) return i;
    }
    return null;
  }

  StoreSegment _segmentOf(StorePluginItem i) {
    if (!_publicMarketplaces.contains(i.marketplace)) {
      return StoreSegment.personal;
    }
    return i.listing?.isCommunity == true
        ? StoreSegment.community
        : StoreSegment.public;
  }

  /// Reference storeItemMatches: the search sees the name, the id, the
  /// marketplace, the display name, the description, the category and the
  /// author, in the reader's language.
  bool _matches(StorePluginItem i, String keyword, String locale) {
    final haystack = [
      i.name,
      i.id,
      i.marketplace,
      resolveLocalizedText(
        locale,
        i.displayName,
        i.listing?.displayNameI18n ?? const {},
      ),
      resolveLocalizedText(
        locale,
        i.description ?? '',
        i.listing?.descriptionI18n ?? const {},
      ),
      i.listing?.category ?? '',
      i.listing?.author ?? '',
    ].join('\n').toLowerCase();
    return haystack.contains(keyword);
  }

  /// Reference selectFeaturedItems: the public marketplaces' own `featured`
  /// names, in the order the manifests list them, first match per name.
  List<StorePluginItem> _featured(List<StorePluginItem> publicItems) {
    final byName = <String, StorePluginItem>{};
    for (final i in publicItems) {
      byName.putIfAbsent(i.name, () => i);
    }
    final out = <StorePluginItem>[];
    final seen = <String>{};
    for (final m in _c.marketplaces) {
      if (!_publicMarketplaces.contains(m.id)) continue;
      for (final name in m.featured) {
        final item = byName[name];
        if (item != null && seen.add(item.id)) out.add(item);
      }
    }
    return out;
  }

  /// Reference groupItemsByCategory + sortPluginStoreEntries: known categories
  /// in the product's order, unknown ones after them by name, `other` last, and
  /// the four document plugins first inside their category.
  List<(String, List<StorePluginItem>)> _categories(
    List<StorePluginItem> items,
    String locale,
  ) {
    String categoryOf(StorePluginItem i) {
      final raw = (i.listing?.category ?? '').trim();
      if (raw == 'guides') return 'utilities';
      return raw.isEmpty ? 'other' : raw;
    }

    int categoryRank(String c) {
      if (c == 'other') return 1 << 20;
      final i = _categoryOrder.indexOf(c);
      return i == -1 ? 500 + c.codeUnitAt(0) : i;
    }

    int documentRank(StorePluginItem i) {
      const names = ['pdf', 'presentations', 'spreadsheets', 'documents'];
      if (!_publicMarketplaces.contains(i.marketplace)) return names.length;
      final at = names.indexOf(i.name);
      return at == -1 ? names.length : at;
    }

    final sorted = [...items]
      ..sort((a, b) {
        final byCategory = categoryRank(
          categoryOf(a),
        ).compareTo(categoryRank(categoryOf(b)));
        if (byCategory != 0) return byCategory;
        final byDocument = documentRank(a).compareTo(documentRank(b));
        if (byDocument != 0) return byDocument;
        final an = resolveLocalizedText(
          locale,
          a.displayName,
          a.listing?.displayNameI18n ?? const {},
        );
        final bn = resolveLocalizedText(
          locale,
          b.displayName,
          b.listing?.displayNameI18n ?? const {},
        );
        return an.toLowerCase().compareTo(bn.toLowerCase());
      });
    final groups = <String, List<StorePluginItem>>{};
    for (final i in sorted) {
      (groups[categoryOf(i)] ??= []).add(i);
    }
    return [for (final e in groups.entries) (e.key, e.value)];
  }

  /// Reference sortPersonalMarketplaceGroups: newest refresh first, sources
  /// never refreshed last, display name as the stable tiebreak.
  List<(String, List<StorePluginItem>)> _personalGroups(
    List<StorePluginItem> items,
    String locale,
  ) {
    final lastUpdated = {for (final m in _c.marketplaces) m.id: m.lastUpdated};
    final byMarketplace = <String, List<StorePluginItem>>{};
    for (final i in items) {
      (byMarketplace[i.marketplace] ??= []).add(i);
    }
    final groups = [
      for (final e in byMarketplace.entries)
        (
          e.key,
          [...e.value]..sort(
            (a, b) =>
                resolveLocalizedText(
                  locale,
                  a.displayName,
                  a.listing?.displayNameI18n ?? const {},
                ).toLowerCase().compareTo(
                  resolveLocalizedText(
                    locale,
                    b.displayName,
                    b.listing?.displayNameI18n ?? const {},
                  ).toLowerCase(),
                ),
          ),
        ),
    ];
    groups.sort((a, b) {
      final at = lastUpdated[a.$1] ?? '';
      final bt = lastUpdated[b.$1] ?? '';
      if (at != bt) return bt.compareTo(at);
      return _marketplaceTitle(
        a.$1,
      ).toLowerCase().compareTo(_marketplaceTitle(b.$1).toLowerCase());
    });
    return groups;
  }

  String _marketplaceTitle(String id) {
    final l = widget.scope.l;
    if (id == 'claude-plugins-official') {
      return l.settingsPluginsMarketplaceClaudeCodePlugins;
    }
    for (final m in _c.marketplaces) {
      if (m.id == id && m.name.isNotEmpty) return m.name;
    }
    return id;
  }

  String _categoryLabel(String category) {
    final l = widget.scope.l;
    return switch (category) {
      'productivity' => l.settingsPluginsStoreCategoryProductivity,
      'developer-tools' => l.settingsPluginsStoreCategoryDeveloperTools,
      'utilities' => l.settingsPluginsStoreCategoryUtilities,
      'finance' => l.settingsPluginsStoreCategoryFinance,
      'legal' => l.settingsPluginsStoreCategoryLegal,
      'template' => l.settingsPluginsStoreCategoryTemplate,
      'other' => l.settingsPluginsStoreCategoryOther,
      _ => category,
    };
  }

  // ---------------------------------------------------------------- widgets

  Widget _card(StorePluginItem i) => StoreCard(
    key: ValueKey('store-card-${i.id}'),
    item: i,
    busy: _busy.contains(i.id),
    onOpen: () => setState(() => _detailId = i.id),
    onInstall: _c.onPluginInstall == null ? null : () => _install(i),
    onUpdate: _c.onPluginUpdate == null ? null : () => _update(i),
    onToggle: _c.onPluginToggle == null ? null : (v) => _toggle(i, v),
    onUninstall: _c.onPluginUninstall == null ? null : () => _uninstall(i),
  );

  /// A group of cards: every card while expanded, the first six plus the
  /// reference's "See A, B, and N more" row while collapsed, and "Show less"
  /// once it is expanded and longer than six.
  Widget _group(String key, List<StorePluginItem> items) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final locale = Localizations.localeOf(context).toLanguageTag();
    final collapsed = _collapsed.contains(key);
    final shown = collapsed && items.length > _visiblePerGroup
        ? items.sublist(0, _visiblePerGroup)
        : items;
    final hidden = collapsed
        ? items.sublist(shown.length)
        : const <StorePluginItem>[];
    void toggle() => setState(() {
      if (!_collapsed.remove(key)) _collapsed.add(key);
    });
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final i in shown) _card(i),
        if (hidden.isNotEmpty)
          _GroupToggle(
            key: ValueKey('store-more-$key'),
            avatars: hidden.take(3).toList(),
            label: l.settingsPluginsStoreViewMore(
              hidden.length > 2 ? hidden.length - 2 : 0,
              [
                for (final i in hidden.take(2))
                  resolveLocalizedText(
                    locale,
                    i.displayName,
                    i.listing?.displayNameI18n ?? const {},
                  ),
              ].join(l.commonListSeparator),
            ),
            onTap: toggle,
          )
        else if (items.length > _visiblePerGroup)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: 4),
            child: Semantics(
              button: true,
              child: InkWell(
                onTap: toggle,
                borderRadius: BorderRadius.circular(12),
                child: Padding(
                  padding: const EdgeInsetsDirectional.symmetric(
                    horizontal: 8,
                    vertical: 10,
                  ),
                  child: Text(
                    l.settingsPluginsStoreShowLess,
                    style: t.base.copyWith(color: c.foregroundSubtle),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }

  /// Reference's dashed "nothing here" note: a bordered box, not the tall empty
  /// state, because it sits inside a section that may still have other groups.
  Widget _note(String text, {bool centered = false}) {
    final c = context.colors;
    final t = context.typography;
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.border),
      ),
      child: Text(
        text,
        textAlign: centered ? TextAlign.center : TextAlign.start,
        style: t.base.copyWith(color: c.foregroundSubtle),
      ),
    );
  }

  Widget _section(String title, List<Widget> children) => Padding(
    padding: const EdgeInsetsDirectional.only(bottom: 8),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        StoreSectionHeader(title: title),
        const SizedBox(height: 4),
        ...children,
      ],
    ),
  );

  Widget _segmentsAndSearch() {
    final l = widget.scope.l;
    final pills = [
      StoreSegmentPill(
        label: l.settingsPluginsStoreSegmentPublic,
        active: _seg == StoreSegment.public,
        onTap: () => setState(() => _seg = StoreSegment.public),
      ),
      StoreSegmentPill(
        label: l.settingsPluginsStoreSegmentCommunity,
        active: _seg == StoreSegment.community,
        onTap: () => setState(() => _seg = StoreSegment.community),
      ),
      StoreSegmentPill(
        label: l.settingsPluginsStoreSegmentPersonal,
        active: _seg == StoreSegment.personal,
        onTap: () => setState(() => _seg = StoreSegment.personal),
      ),
    ];
    final search = SettingsSearchField(
      controller: _q,
      hint: l.settingsPluginsStoreSearchPlaceholder,
      clearLabel: l.settingsSearchClear,
      onChanged: (_) => setState(() {}),
    );
    // Reference: one row when the page is wide enough for the pills and a 14rem
    // search, two when it is not. At phone width that means the search takes its
    // own line at full width instead of a squeezed 240dp box.
    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth < 520) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Wrap(spacing: 4, runSpacing: 4, children: pills),
              const SizedBox(height: 8),
              search,
            ],
          );
        }
        return Row(
          children: [
            Expanded(child: Wrap(spacing: 4, runSpacing: 4, children: pills)),
            const SizedBox(width: 12),
            SizedBox(width: 280, child: search),
          ],
        );
      },
    );
  }

  Widget _body(List<StorePluginItem> items) {
    final l = widget.scope.l;
    final locale = Localizations.localeOf(context).toLanguageTag();
    final keyword = _q.text.trim().toLowerCase();
    final loading =
        _c.storePluginsListLoad.phase == LoadPhase.loading ||
        _c.storePluginsListLoad.phase == LoadPhase.connecting;
    final segmentItems = [
      for (final i in items)
        if (_segmentOf(i) == _seg) i,
    ];

    if (keyword.isNotEmpty) {
      final hits =
          [
            for (final i in segmentItems)
              if (_matches(i, keyword, locale)) i,
          ]..sort(
            (a, b) =>
                resolveLocalizedText(
                  locale,
                  a.displayName,
                  a.listing?.displayNameI18n ?? const {},
                ).toLowerCase().compareTo(
                  resolveLocalizedText(
                    locale,
                    b.displayName,
                    b.listing?.displayNameI18n ?? const {},
                  ).toLowerCase(),
                ),
          );
      return _section(l.settingsPluginsStoreSearchResults(hits.length), [
        if (hits.isEmpty) _note(l.settingsPluginsStoreSearchEmpty),
        for (final i in hits) _card(i),
      ]);
    }

    if (_seg == StoreSegment.personal) {
      final groups = _personalGroups(segmentItems, locale);
      if (groups.isEmpty) return _note(l.settingsPluginsStorePersonalEmpty);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final g in groups)
            _section(_marketplaceTitle(g.$1), [
              _group('marketplace:${g.$1}', g.$2),
            ]),
        ],
      );
    }

    if (_seg == StoreSegment.community && segmentItems.isEmpty) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 24),
        child: Text(
          l.settingsPluginsStoreCommunityEmpty,
          textAlign: TextAlign.center,
          style: context.typography.base.copyWith(
            color: context.colors.foregroundSubtle,
          ),
        ),
      );
    }

    final featured = _featured(segmentItems);
    final categories = _categories(segmentItems, locale);
    if (featured.isEmpty && categories.isEmpty) {
      return _note(
        loading
            ? l.settingsPluginsMarketplaceCatalogLoading
            : l.settingsPluginsMarketplacePluginsEmpty,
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (featured.isNotEmpty)
          _section(l.settingsPluginsStoreFeatured, [
            _group('featured:${_seg.name}', featured),
          ]),
        for (final g in categories)
          _section(_categoryLabel(g.$1), [_group('category:${g.$1}', g.$2)]),
      ],
    );
  }

  Widget _header() {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    return Row(
      children: [
        // No page-level back chevron: on a phone the settings page's own app
        // bar carries back, and a second one a row below reads as a mistake.
        // The title row keeps the title and the actions only.
        Expanded(
          child: Text(
            // The reference's store header title is workspace.openPluginsSettings
            // ("Plugin Marketplace"); "Browse all plugins" is only the detail
            // page's back label.
            l.workspaceOpenPluginsSettings,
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
          icon: Icon(
            Icons.storefront_outlined,
            size: 20,
            color: c.foregroundSubtle,
          ),
          onPressed: _sources,
        ),
        if (_c.onStoreRefresh != null)
          IconButton(
            tooltip: l.commonRefresh,
            icon: Icon(Icons.refresh, size: 20, color: c.foregroundSubtle),
            onPressed: () => _c.onStoreRefresh!(),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final items = _items();
    final detail = _find(items, _detailId);
    if (detail != null) return _detail(detail);
    return ListenableBuilder(
      listenable: _q,
      builder: (context, _) => SectionStack(
        gap: 16,
        children: [
          _header(),
          ..._review(),
          _segmentsAndSearch(),
          if (_error != null)
            Text(
              _error!,
              style: context.typography.sm.copyWith(
                color: context.colors.destructive,
              ),
            ),
          _body(items),
        ],
      ),
    );
  }

  Widget _detail(StorePluginItem item) {
    final l = widget.scope.l;
    final c = context.colors;
    final t = context.typography;
    final locale = Localizations.localeOf(context).toLanguageTag();
    final listing = item.listing;
    final description = resolveLocalizedText(
      locale,
      item.description ?? '',
      listing?.descriptionI18n ?? const {},
    );
    final prompts = listing?.examplePrompts ?? const <String>[];
    final canTry = _c.onPluginTry != null;
    // The listing's banner, https only; '' means the listing has none.
    final banner = switch (listing?.heroImageUrl) {
      final u? when u.isNotEmpty => u,
      _ => null,
    };
    final busy = _busy.contains(item.id);

    final developer = listing?.author ?? '';
    final category = (listing?.category ?? '').trim();
    final links = <(String, String)>[
      if ((listing?.homepageUrl ?? '').isNotEmpty)
        (l.settingsPluginsStoreInfoWebsite, listing!.homepageUrl),
      if ((listing?.privacyPolicyUrl ?? '').isNotEmpty)
        (l.settingsPluginsStoreInfoPrivacyPolicy, listing!.privacyPolicyUrl),
      if ((listing?.termsOfServiceUrl ?? '').isNotEmpty)
        (l.settingsPluginsStoreInfoTermsOfService, listing!.termsOfServiceUrl),
    ];
    final hasInfo =
        developer.isNotEmpty ||
        category.isNotEmpty ||
        item.version.isNotEmpty ||
        links.isNotEmpty;

    Widget infoRow(String label, String value) => Padding(
      padding: const EdgeInsetsDirectional.only(bottom: 10),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 128,
            child: Text(
              label,
              style: t.base.copyWith(color: c.foregroundSubtle),
            ),
          ),
          Expanded(
            child: Text(
              value,
              textDirection: settingsTextDirection(value, context),
              style: t.base.copyWith(color: c.foreground),
            ),
          ),
        ],
      ),
    );

    return SectionStack(
      gap: 16,
      children: [
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: Semantics(
            button: true,
            child: InkWell(
              onTap: () => setState(() => _detailId = null),
              borderRadius: BorderRadius.circular(12),
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  minHeight: ReevSpacing.minTouchTarget,
                ),
                child: Text(
                  l.settingsPluginsStoreBrowseAll,
                  style: t.base.copyWith(color: c.foregroundSubtle),
                ),
              ),
            ),
          ),
        ),
        // Aligned, not stretched: SectionStack is a stretch column and a
        // 64dp tile told to fill the cross axis is a 390dp band.
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: PluginStoreAvatar(item: item, size: 64, radius: 16),
        ),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Wrap(
                spacing: 8,
                runSpacing: 4,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Text(
                    resolveLocalizedText(
                      locale,
                      item.displayName,
                      listing?.displayNameI18n ?? const {},
                    ),
                    textDirection: settingsTextDirection(
                      item.displayName,
                      context,
                    ),
                    style: t.xl.copyWith(
                      color: c.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  PluginStorePaidPlanBadge(item: item),
                ],
              ),
            ),
            const SizedBox(width: 8),
            Wrap(
              spacing: 6,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                if (item.installed)
                  StoreUpdateButton(
                    item: item,
                    busy: busy,
                    onPressed: _c.onPluginUpdate == null
                        ? null
                        : () => _update(item),
                  ),
                if (item.installed)
                  StoreItemMenu(
                    item: item,
                    busy: busy,
                    onToggle: _c.onPluginToggle == null
                        ? null
                        : (v) => _toggle(item, v),
                    onUninstall: _c.onPluginUninstall == null
                        ? null
                        : () => _uninstall(item),
                  ),
                if (item.installed && canTry)
                  StorePillButton(
                    label: l.settingsPluginsStoreTryNow,
                    primary: true,
                    icon: Icons.forum_outlined,
                    onPressed: () => _try(item, ''),
                  ),
                if (!item.installed)
                  StoreInstallButton(
                    item: item,
                    busy: busy,
                    onPressed: _c.onPluginInstall == null
                        ? null
                        : () => _install(item),
                  ),
              ],
            ),
          ],
        ),
        if (description.isNotEmpty)
          Text(
            description,
            textDirection: settingsTextDirection(description, context),
            style: t.base.copyWith(color: c.foregroundSubtle),
          ),
        if (item.orphaned)
          Row(
            children: [
              Icon(Icons.warning_amber_rounded, size: 15, color: c.warning),
              const SizedBox(width: 6),
              Expanded(
                child: Text(
                  l.settingsPluginsStoreSourceMissing,
                  style: t.base.copyWith(color: c.warning),
                ),
              ),
            ],
          ),
        // Reference HeroSection: draws when there is a banner or a prompt.
        // Capsules need somewhere to go, so they follow canTry; the banner and
        // its enlarge button do not.
        if (banner != null || (canTry && prompts.isNotEmpty))
          StoreHeroSection(
            item: item,
            prompts: canTry ? prompts : const [],
            heroImageUrl: banner,
            onUsePrompt: (p) => _try(item, p),
          ),
        if (hasInfo)
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              StoreSectionHeader(title: l.settingsPluginsStoreInfoTitle),
              const SizedBox(height: 10),
              if (developer.isNotEmpty)
                infoRow(l.settingsPluginsStoreInfoDeveloper, developer),
              if (category.isNotEmpty)
                infoRow(
                  l.settingsPluginsStoreInfoCategory,
                  _categoryLabel(category == 'guides' ? 'utilities' : category),
                ),
              if (item.version.isNotEmpty)
                infoRow(l.settingsPluginsStoreInfoVersion, item.version),
              for (final link in links)
                Padding(
                  padding: const EdgeInsetsDirectional.only(bottom: 10),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      SizedBox(
                        width: 128,
                        child: Text(
                          link.$1,
                          style: t.base.copyWith(color: c.foregroundSubtle),
                        ),
                      ),
                      Expanded(
                        child: _c.onLaunchUrl == null
                            ? Text(
                                link.$2,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: t.base.copyWith(color: c.foreground),
                              )
                            : Semantics(
                                button: true,
                                link: true,
                                label: '${link.$1}: ${link.$2}',
                                excludeSemantics: true,
                                child: InkWell(
                                  onTap: () => _c.onLaunchUrl!(link.$2),
                                  borderRadius: BorderRadius.circular(8),
                                  child: ConstrainedBox(
                                    constraints: const BoxConstraints(
                                      minHeight: ReevSpacing.minTouchTarget,
                                    ),
                                    // Top-aligned inside the 48dp target, so the
                                    // URL sits on the same line as its label
                                    // instead of floating to the middle of it.
                                    child: Align(
                                      alignment: AlignmentDirectional.topStart,
                                      child: Padding(
                                        padding:
                                            const EdgeInsetsDirectional.only(
                                              top: 2,
                                            ),
                                        child: Row(
                                          children: [
                                            Flexible(
                                              child: Text(
                                                link.$2,
                                                maxLines: 1,
                                                overflow: TextOverflow.ellipsis,
                                                style: t.base.copyWith(
                                                  color: c.foreground,
                                                ),
                                              ),
                                            ),
                                            const SizedBox(width: 6),
                                            Icon(
                                              Icons.open_in_new,
                                              size: 14,
                                              color: c.foregroundSubtle,
                                            ),
                                          ],
                                        ),
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        if (_error != null)
          Text(_error!, style: t.sm.copyWith(color: c.destructive)),
      ],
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
}

/// The collapsed group's "See A, B, and N more" row: the first three hidden
/// avatars, then the sentence. One row, so a long category costs one line
/// instead of twenty cards.
class _GroupToggle extends StatelessWidget {
  const _GroupToggle({
    super.key,
    required this.avatars,
    required this.label,
    required this.onTap,
  });
  final List<StorePluginItem> avatars;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      button: true,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(12),
        child: Padding(
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: 8,
            vertical: 10,
          ),
          child: Row(
            children: [
              for (final i in avatars)
                Padding(
                  padding: const EdgeInsetsDirectional.only(end: 4),
                  child: PluginStoreAvatar(item: i, size: 20, radius: 6),
                ),
              const SizedBox(width: 4),
              Expanded(
                child: Text(
                  label,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: t.base.copyWith(color: c.foregroundSubtle),
                ),
              ),
            ],
          ),
        ),
      ),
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
      'mcp' =>
        p.mcpServers.length == 1
            ? 'This plugin ships 1 MCP server (${p.mcpServers.first}), awaiting your review'
            : 'This plugin ships ${p.mcpServers.length} MCP servers (${p.mcpServers.join(', ')}), awaiting your review',
      _ =>
        p.scripts.length == 1
            ? 'This plugin ships 1 script (${p.scripts.first}), awaiting your review'
            : 'This plugin ships ${p.scripts.length} scripts, awaiting your review',
    };
    return '${p.id} · $names';
  }

  static String allowedKinds(Set<String> kinds) {
    final labels = [
      for (final k in ['hooks', 'mcp', 'scripts'])
        if (kinds.contains(k)) kindLabel(k),
    ];
    return labels.isEmpty ? '' : 'Allowed: ${labels.join(', ')}';
  }
}
