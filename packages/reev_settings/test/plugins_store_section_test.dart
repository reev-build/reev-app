import 'package:flutter/widgets.dart';
import 'dart:convert';

import 'package:material_ui/material_ui.dart'
    show
        Dialog,
        FilledButton,
        Icons,
        Image,
        MaterialApp,
        MemoryImage,
        TextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// Real plugins/overview payload shapes (plugins_agent.rs overview, available
/// summary with `listing`, marketplace summary with `featured`/`lastUpdated`,
/// installed summary with `enabled`/`updateStatus`/`latestVersion`) through the
/// shipping mappers the app glue calls.
///
/// The count on one titled group's header, scoped so the other groups' counts on
/// the same page cannot satisfy the finder.
Finder _groupCount(String title, String count) => find.descendant(
  of: find.ancestor(
    of: find.text(title),
    matching: find.byType(SettingsResourceGroup),
  ),
  matching: find.text(count),
);

const _marketplaces = <Map<String, Object?>>[
  {
    'id': 'zcode-official',
    'name': 'ZCode Official',
    'source': 'https://cdn-zcode.z.ai/zcode/official-plugin/marketplace.json',
    'pluginCount': 4,
    'isOfficial': true,
    'lastUpdated': '2026-12-06T10:00:00.000Z',
    'featured': ['Documents', 'PDF', 'Polaris Theme Pack'],
  },
  {
    'id': 'claude-plugins-official',
    'name': 'claude-plugins-official',
    'source': 'anthropics/claude-plugins-official',
    'pluginCount': 0,
    'isOfficial': true,
    'lastUpdated': '2026-12-05T10:00:00.000Z',
  },
  {
    'id': 'quasar-plugins',
    'name': 'Quasar Plugins',
    'source': 'https://example.com/quasar/marketplace.json',
    'pluginCount': 1,
    'lastUpdated': '2026-12-07T09:00:00.000Z',
    'refreshFailure': {'code': 'marketplace.refreshFailed'},
  },
  {
    'id': 'harbor-tools',
    'name': 'Harbor Tools',
    'source': 'github:harbor/plugins',
    'pluginCount': 1,
  },
];

const _catalog = <Map<String, Object?>>[
  {
    'id': 'Documents@zcode-official',
    'name': 'Documents',
    'marketplace': 'zcode-official',
    'installed': true,
    'description': 'Read and write office documents.',
    'version': '1.4.0',
    'listing': {
      'publisherType': 'official',
      'displayName': 'Documents',
      'icon': 'http://insecure.example.com/documents.png',
      'category': 'productivity',
      'author': 'ZCode Labs',
      'homepage': 'https://zcode.z.ai/documents',
      'privacyPolicy': 'https://zcode.z.ai/privacy',
      'termsOfService': 'https://zcode.z.ai/terms',
      'examplePrompts': ['Summarize this pdf', 'Turn this csv into a table'],
      'heroImage': 'https://zcode.z.ai/hero-documents.png',
    },
  },
  {
    'id': 'PDF@zcode-official',
    'name': 'PDF',
    'marketplace': 'zcode-official',
    'installed': false,
    'description': 'Fill and merge PDF files.',
    'version': '2.0.1',
    'listing': {
      'publisherType': 'official',
      'displayName': 'PDF',
      'category': 'productivity',
      'author': 'ZCode Labs',
      // Plain http: the band must refuse it, so this entry draws no banner.
      'heroImage': 'http://insecure.example.com/hero-pdf.png',
    },
  },
  {
    'id': 'Polaris Theme Pack@zcode-official',
    'name': 'Polaris Theme Pack',
    'marketplace': 'zcode-official',
    'installed': false,
    'description': 'Midnight themes for the editor.',
    'version': '3.2.0',
    'listing': {
      'publisherType': 'official',
      'displayName': 'Polaris Theme Pack',
      'category': 'utilities',
      'author': 'Quasar Studio',
      'requiresPaidPlan': true,
    },
  },
  {
    'id': 'Ledger Export@zcode-official',
    'name': 'Ledger Export',
    'marketplace': 'zcode-official',
    'installed': false,
    'description': 'Export session ledgers to CSV.',
    'version': '1.0.4',
    'listing': {
      'publisherType': 'community',
      'displayName': 'Ledger Export',
      'category': 'finance',
      'author': 'Nadia Hassan',
    },
  },
  {
    'id': 'Harbor Deploy@harbor-tools',
    'name': 'Harbor Deploy',
    'marketplace': 'harbor-tools',
    'installed': true,
    'description': 'Ship a build to the harbor registry.',
    'version': '0.8.1',
    'listing': {
      'displayName': 'Harbor Deploy',
      'category': 'developer-tools',
      'author': 'Harbor',
    },
  },
  {
    'id': 'Quasar Themes@quasar-plugins',
    'name': 'Quasar Themes',
    'marketplace': 'quasar-plugins',
    'installed': false,
    'description': 'Theme collection from Quasar.',
    'version': '0.3.0',
  },
];

const _installed = <Map<String, Object?>>[
  {
    'id': 'Documents@zcode-official',
    'name': 'Documents',
    'marketplace': 'zcode-official',
    'enabled': true,
    'scope': 'user',
    'installPath': '/data/plugins/documents',
    'version': '1.4.0',
    'description': 'Read and write office documents.',
    'installedAt': '2026-12-02T08:00:00.000Z',
    'updateStatus': 'none',
  },
  {
    'id': 'Harbor Deploy@harbor-tools',
    'name': 'Harbor Deploy',
    'marketplace': 'harbor-tools',
    'enabled': false,
    'scope': 'user',
    'installPath': '/data/plugins/harbor',
    'version': '0.8.1',
    'description': 'Ship a build to the harbor registry.',
    'installedAt': '2026-12-03T08:00:00.000Z',
    'updateStatus': 'update-available',
    'latestVersion': '0.9.0',
  },
  // Installed from a source that is gone: visible, manageable, never updatable.
  {
    'id': 'Old Tool@ghost-source',
    'name': 'Old Tool',
    'marketplace': 'ghost-source',
    'enabled': true,
    'scope': 'user',
    'installPath': '/data/plugins/old',
    'version': '1.0.0',
    'installedAt': '2026-11-20T08:00:00.000Z',
    'updateStatus': 'update-available',
    'latestVersion': '1.1.0',
  },
];

/// Ten entries in one category, so the reference's collapse branch actually
/// runs: six cards, then "See A, B, and N more". With one-to-three-item groups
/// the branch was drawn by code no image ever showed.
const _collapseNames = [
  'Atlas',
  'Beacon',
  'Canvas',
  'Draft',
  'Ember',
  'Field',
  'Glyph',
  'Harbor',
  'Inkwell',
  'Journal',
];

SettingsController _collapseCtl() {
  final c = SettingsController.fixture();
  c.update((s) {
    s.availablePlugins = [
      for (final n in _collapseNames)
        storePluginItemFromOverview({
          'id': '$n@zcode-official',
          'name': n,
          'marketplace': 'zcode-official',
          'installed': false,
          'description': '$n for the desk.',
          'version': '1.0.0',
          'listing': {
            'publisherType': 'official',
            'displayName': n,
            'category': 'productivity',
            'author': 'ZCode Labs',
          },
        }),
    ];
    s.plugins = const [];
    s.marketplaces = [
      for (final e in _marketplaces) marketplaceFromOverview(e),
    ];
  });
  return c;
}

SettingsController _ctl() {
  final c = SettingsController.fixture();
  c.update((s) {
    s.availablePlugins = [
      for (final e in _catalog) storePluginItemFromOverview(e),
    ];
    s.plugins = [for (final e in _installed) pluginItemFromOverview(e)];
    s.marketplaces = [
      for (final e in _marketplaces) marketplaceFromOverview(e),
    ];
  });
  return c;
}

Future<void> _openStore(
  WidgetTester t,
  SettingsController c, {
  Size size = const Size(390, 844),
  bool rtl = false,
}) async {
  await pumpAt(
    t,
    settingsApp(section: SettingsSectionId.plugin, controller: c, rtl: rtl),
    size,
  );
  // By icon, not label: the label is localized and this helper runs in `ar`
  // for the RTL golden too.
  await t.tap(find.widgetWithIcon(SettingsPillButton, Icons.add).first);
  await t.pumpAndSettle();
}

Finder _card(String id) => find.byKey(ValueKey('store-card-$id'));

/// A featured entry is drawn twice on purpose - once on the Featured shelf and
/// once in its category group - so taps take the first.
Finder _cardFirst(String id) => _card(id).first;

Finder _inCard(String id, Finder f) =>
    find.descendant(of: _card(id).first, matching: f);

void main() {
  group('storePluginItemFromOverview / marketplaceFromOverview', () {
    test('map the overview shapes', () {
      final c = _ctl();
      expect(c.availablePlugins[0].id, 'Documents@zcode-official');
      expect(c.availablePlugins[0].version, '1.4.0');
      expect(c.availablePlugins[1].installed, isFalse);
      expect(c.marketplaces[0].official, isTrue);
      expect(c.marketplaces[2].refreshFailed, isTrue);
      expect(c.marketplaces[2].pluginCount, 1);
      expect(c.marketplaces[3].source, 'github:harbor/plugins');
    });

    test('a listing carries what the card and the detail draw', () {
      final c = _ctl();
      final docs = c.availablePlugins[0];
      expect(docs.listing, isNotNull);
      expect(docs.displayName, 'Documents');
      expect(docs.listing!.category, 'productivity');
      expect(docs.listing!.author, 'ZCode Labs');
      expect(docs.listing!.requiresPaidPlan, isFalse);
      expect(docs.listing!.examplePrompts, [
        'Summarize this pdf',
        'Turn this csv into a table',
      ]);
      // An http icon is not fetched: the store page is not a reason to make a
      // plaintext request for third-party artwork.
      expect(docs.listing!.iconUrl, '');
      expect(docs.listing!.homepageUrl, 'https://zcode.z.ai/documents');
      expect(c.availablePlugins[2].listing!.requiresPaidPlan, isTrue);
    });

    test('missing optionals stay empty', () {
      final m = marketplaceFromOverview({'id': 'x'});
      expect(m.name, 'x');
      expect(m.source, '');
      expect(m.pluginCount, 0);
      expect(m.official, isFalse);
      expect(m.refreshFailed, isFalse);
      expect(m.featured, isEmpty);
      expect(m.lastUpdated, '');
      expect(
        storePluginItemFromOverview({'name': 'a', 'marketplace': 'b'}).listing,
        isNull,
      );
    });

    test('the join takes install state from installedPlugins', () {
      final c = _ctl();
      final items = buildStoreItems(
        available: c.availablePlugins,
        installed: c.plugins,
        marketplaces: c.marketplaces,
      );
      StorePluginItem byId(String id) => items.firstWhere((i) => i.id == id);
      expect(byId('Documents@zcode-official').installed, isTrue);
      expect(byId('Documents@zcode-official').enabled, isTrue);
      expect(byId('PDF@zcode-official').installed, isFalse);
      final harbor = byId('Harbor Deploy@harbor-tools');
      expect(harbor.installed, isTrue);
      expect(harbor.enabled, isFalse, reason: 'disabled in the registry');
      expect(harbor.hasUpdate, isTrue);
      expect(harbor.updateTo, '0.9.0');
      final orphan = byId('Old Tool@ghost-source');
      expect(orphan.orphaned, isTrue);
      expect(
        orphan.hasUpdate,
        isFalse,
        reason: 'a missing source cannot deliver the update it still reports',
      );
    });

    test(
      'a marketplace list we never loaded does not mark installs orphaned',
      () {
        final c = _ctl();
        final items = buildStoreItems(
          available: const [],
          installed: c.plugins,
          marketplaces: const [],
          marketplaceAvailabilityKnown: false,
        );
        expect(items.every((i) => !i.orphaned), isTrue);
      },
    );
  });

  testWidgets('browse entry opens the store on the Public segment', (t) async {
    await _openStore(t, _ctl());
    // The reference titles the store page "Plugin Marketplace"; the back
    // label belongs to the detail page.
    expect(find.text('Plugin Marketplace'), findsOneWidget);
    // Public is the official marketplace only, and community entries live in
    // their own segment.
    // The three featured names are drawn on the shelf and again in their
    // category group, which is what the reference does.
    expect(_card('Documents@zcode-official'), findsNWidgets(2));
    expect(_card('PDF@zcode-official'), findsNWidgets(2));
    expect(_card('Polaris Theme Pack@zcode-official'), findsNWidgets(2));
    expect(_card('Ledger Export@zcode-official'), findsNothing);
    expect(_card('Harbor Deploy@harbor-tools'), findsNothing);
    // Featured shelf first, then the category groups.
    expect(find.text('Featured'), findsOneWidget);
    expect(find.text('Productivity'), findsOneWidget);
    expect(find.text('Utilities'), findsOneWidget);
  });

  testWidgets('featured follows the manifest order', (t) async {
    await _openStore(t, _ctl());
    // The manifest lists Documents, PDF, Polaris Theme Pack - not the catalog
    // order, which would put PDF before Documents by name.
    final documents = t.getTopLeft(_cardFirst('Documents@zcode-official')).dy;
    final pdf = t.getTopLeft(_cardFirst('PDF@zcode-official')).dy;
    final polaris = t
        .getTopLeft(_cardFirst('Polaris Theme Pack@zcode-official'))
        .dy;
    expect(documents, lessThan(pdf));
    expect(pdf, lessThan(polaris));
  });

  testWidgets('the community segment shows only community publishers', (
    t,
  ) async {
    await _openStore(t, _ctl());
    await t.tap(find.text('Community'));
    await t.pumpAndSettle();
    expect(_card('Ledger Export@zcode-official'), findsOneWidget);
    expect(_card('Documents@zcode-official'), findsNothing);
    expect(find.text('Finance'), findsOneWidget);
  });

  testWidgets('the personal segment groups by source, newest refresh first', (
    t,
  ) async {
    await _openStore(t, _ctl());
    await t.tap(find.text('Personal'));
    await t.pumpAndSettle();
    expect(find.text('Quasar Plugins'), findsOneWidget);
    expect(find.text('Harbor Tools'), findsOneWidget);
    // quasar-plugins refreshed most recently, so its group comes first.
    final quasar = t.getTopLeft(find.text('Quasar Plugins')).dy;
    final harbor = t.getTopLeft(find.text('Harbor Tools')).dy;
    expect(quasar, lessThan(harbor));
    expect(_card('Quasar Themes@quasar-plugins'), findsOneWidget);
    expect(_card('Harbor Deploy@harbor-tools'), findsOneWidget);
  });

  testWidgets('an installed card offers Update and a menu; an orphan says so', (
    t,
  ) async {
    await _openStore(t, _ctl());
    await t.tap(find.text('Personal'));
    await t.pumpAndSettle();
    expect(
      _inCard(
        'Harbor Deploy@harbor-tools',
        find.widgetWithText(StorePillButton, 'Update'),
      ),
      findsOneWidget,
    );
    expect(
      _inCard('Harbor Deploy@harbor-tools', find.text('Disable')),
      findsNothing,
      reason: 'the menu is closed until it is opened',
    );
    expect(
      _inCard(
        'Old Tool@ghost-source',
        find.textContaining('Marketplace source is missing'),
      ),
      findsOneWidget,
    );
    expect(
      _inCard(
        'Old Tool@ghost-source',
        find.widgetWithText(StorePillButton, 'Update'),
      ),
      findsNothing,
      reason: 'no update from a source that is gone',
    );
    expect(
      _inCard('Old Tool@ghost-source', find.text('Update')),
      findsNothing,
      reason: 'not even the badge: a source that is gone cannot deliver it',
    );
  });

  testWidgets('install calls the install hook; failure shows the reason', (
    t,
  ) async {
    final c = _ctl();
    String? installed;
    c.onPluginInstall = (item) async {
      installed = item.id;
      return null;
    };
    await _openStore(t, c);
    await t.tap(_inCard('PDF@zcode-official', find.text('Install')));
    await t.pumpAndSettle();
    expect(installed, 'PDF@zcode-official');

    c.onPluginInstall = (item) async => 'install failed';
    await t.tap(_inCard('PDF@zcode-official', find.text('Install')));
    await t.pumpAndSettle();
    expect(find.text('install failed'), findsOneWidget);
  });

  testWidgets('the card menu disables and uninstalls through the list hooks', (
    t,
  ) async {
    final c = _ctl();
    final toggles = <String>[];
    final uninstalled = <String>[];
    c.onPluginToggle = (item, v) async {
      toggles.add('${item.id}:$v');
      return null;
    };
    c.onPluginUninstall = (item) async {
      uninstalled.add(item.id ?? item.name);
      return null;
    };
    await _openStore(t, c);
    await t.tap(find.text('Personal'));
    await t.pumpAndSettle();

    // Harbor Deploy is disabled in the registry, so the menu offers Enable.
    await t.tap(
      _inCard('Harbor Deploy@harbor-tools', find.byTooltip('More actions')),
    );
    await t.pumpAndSettle();
    expect(find.text('Enable'), findsOneWidget);
    await t.tap(find.text('Enable'));
    await t.pumpAndSettle();
    expect(toggles, ['Harbor Deploy@harbor-tools:true']);

    await t.tap(
      _inCard('Harbor Deploy@harbor-tools', find.byTooltip('More actions')),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('Uninstall'));
    await t.pumpAndSettle();
    // Uninstall asks first: it takes the plugin's cached files with it.
    expect(find.text('Uninstall Harbor Deploy?'), findsOneWidget);
    await t.tap(find.widgetWithText(FilledButton, 'Uninstall'));
    await t.pumpAndSettle();
    expect(uninstalled, ['Harbor Deploy@harbor-tools']);
  });

  testWidgets('update runs from the card', (t) async {
    final c = _ctl();
    String? updated;
    c.onPluginUpdate = (item) async {
      updated = item.id;
      return null;
    };
    await _openStore(t, c);
    await t.tap(find.text('Personal'));
    await t.pumpAndSettle();
    await t.tap(
      _inCard(
        'Harbor Deploy@harbor-tools',
        find.widgetWithText(StorePillButton, 'Update'),
      ),
    );
    await t.pumpAndSettle();
    expect(updated, 'Harbor Deploy@harbor-tools');
  });

  testWidgets('search is scoped to the segment the reader is on', (t) async {
    await _openStore(t, _ctl());
    await t.enterText(find.byType(EditableText).first, 'harbor');
    await t.pumpAndSettle();
    expect(find.text('No plugins match your search'), findsOneWidget);
    await t.tap(find.text('Personal'));
    await t.pumpAndSettle();
    expect(_card('Harbor Deploy@harbor-tools'), findsOneWidget);
    expect(_card('Quasar Themes@quasar-plugins'), findsNothing);
  });

  testWidgets('a long group shows everything, and Show less folds it to six', (
    t,
  ) async {
    final c = _ctl();
    c.update((s) {
      s.availablePlugins = [
        ...s.availablePlugins,
        for (var i = 0; i < 9; i++)
          storePluginItemFromOverview({
            'name': 'Util $i',
            'marketplace': 'zcode-official',
            'version': '1.0.0',
            'listing': {'category': 'utilities'},
          }),
      ];
    });
    // A tall viewport: this test is about how many cards a group draws, not
    // about scrolling to them.
    await _openStore(t, c, size: const Size(390, 2600));
    // Reference default is fully expanded: Utilities holds Polaris plus nine
    // more and every one of them is on the page.
    expect(_card('Util 8@zcode-official'), findsOneWidget);
    expect(find.text('Show less'), findsOneWidget);
    await t.tap(find.text('Show less'));
    await t.pumpAndSettle();
    // Folded: the first six, then the row that names the next two.
    expect(_card('Util 5@zcode-official'), findsNothing);
    expect(
      find.textContaining('See Util 5, Util 6, and 2 more'),
      findsOneWidget,
    );
    await t.tap(find.textContaining('See Util 5, Util 6, and 2 more'));
    await t.pumpAndSettle();
    expect(_card('Util 8@zcode-official'), findsOneWidget);
  });

  testWidgets('the detail page carries the listing information and Try now', (
    t,
  ) async {
    final c = _ctl();
    final tried = <String>[];
    c.onPluginTry = (item, prompt) async => tried.add('${item.id}|$prompt');
    String? launched;
    c.onLaunchUrl = (url) async => launched = url;
    await _openStore(t, c);
    await t.tap(_cardFirst('Documents@zcode-official'));
    await t.pumpAndSettle();

    expect(find.text('Read and write office documents.'), findsOneWidget);
    expect(find.text('Developer'), findsOneWidget);
    expect(find.text('ZCode Labs'), findsOneWidget);
    expect(find.text('Category'), findsOneWidget);
    expect(find.text('Productivity'), findsOneWidget);
    expect(find.text('Version'), findsOneWidget);
    expect(find.text('1.4.0'), findsOneWidget);
    expect(find.text('Website'), findsOneWidget);
    expect(find.text('Privacy policy'), findsOneWidget);
    expect(find.text('Terms of service'), findsOneWidget);

    // The example prompts start a task with the prompt; the top button starts
    // one with the reference alone.
    await t.tap(find.byKey(const ValueKey('store-prompt-Summarize this pdf')));
    await t.pumpAndSettle();
    expect(tried, ['Documents@zcode-official|Summarize this pdf']);
    await t.tap(find.text('Try now'));
    await t.pumpAndSettle();
    expect(tried.last, 'Documents@zcode-official|');

    await t.tap(find.text('https://zcode.z.ai/privacy'));
    await t.pumpAndSettle();
    expect(launched, 'https://zcode.z.ai/privacy');

    // Back returns to the list, not out of the store.
    await t.tap(find.text('Browse all plugins').last);
    await t.pumpAndSettle();
    expect(_card('Documents@zcode-official'), findsWidgets);
  });

  testWidgets('a catalog entry offers Install on its detail page', (t) async {
    final c = _ctl();
    String? installed;
    c.onPluginInstall = (item) async {
      installed = item.id;
      return null;
    };
    await _openStore(t, c);
    await t.tap(_cardFirst('Polaris Theme Pack@zcode-official'));
    await t.pumpAndSettle();
    expect(find.text('Coding Plan'), findsWidgets);
    expect(find.text('Quasar Studio'), findsOneWidget);
    await t.tap(find.text('Install'));
    await t.pumpAndSettle();
    expect(installed, 'Polaris Theme Pack@zcode-official');
  });

  testWidgets('browse entry hidden until the hub answers', (t) async {
    final c = SettingsController.fixture();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    expect(find.text('Browse plugins'), findsNothing);
  });

  testWidgets('sources sheet: official locked, refresh and remove call hooks', (
    t,
  ) async {
    final c = _ctl();
    String? refreshed;
    String? removed;
    c.onMarketplaceRefresh = (m) async {
      refreshed = m.id;
      return null;
    };
    c.onMarketplaceRemove = (m) async {
      removed = m.id;
      return null;
    };
    await _openStore(t, c);
    await t.tap(find.byTooltip('Marketplace sources'));
    await t.pumpAndSettle();
    expect(find.text('ZCode Official'), findsOneWidget);
    expect(find.text('Official'), findsWidgets);
    expect(find.text('Quasar Plugins'), findsWidgets);
    // Two remove buttons (the two official sources have none) and four refresh
    // buttons.
    expect(find.byTooltip('Remove this marketplace'), findsNWidgets(2));
    expect(find.byTooltip('Refresh this marketplace'), findsNWidgets(4));
    await t.tap(find.byTooltip('Refresh this marketplace').first);
    await t.pumpAndSettle();
    expect(refreshed, 'zcode-official');
    await t.tap(find.byTooltip('Remove this marketplace').first);
    await t.pumpAndSettle();
    expect(removed, 'quasar-plugins');
  });

  testWidgets('sources sheet: add calls the add hook with the source', (
    t,
  ) async {
    final c = _ctl();
    String? added;
    c.onMarketplaceAdd = (source) async {
      added = source;
      return null;
    };
    await _openStore(t, c);
    await t.tap(find.byTooltip('Marketplace sources'));
    await t.pumpAndSettle();
    await t.enterText(
      find.byType(TextField).last,
      'https://example.com/m/marketplace.json',
    );
    await t.tap(find.text('Add marketplace'));
    await t.pumpAndSettle();
    expect(added, 'https://example.com/m/marketplace.json');
  });

  testWidgets('a long category collapses to six and names the rest', (t) async {
    await _openStore(t, _collapseCtl(), size: const Size(390, 1800));
    // The reference opens every group expanded: all ten cards, and the toggle
    // reads "Show less".
    for (final n in _collapseNames) {
      expect(_card('$n@zcode-official'), findsOneWidget);
    }
    expect(find.text('Show less'), findsOneWidget);

    await t.tap(find.text('Show less'));
    await t.pumpAndSettle();
    // Six cards, and the four after them are not drawn.
    expect(_card('Field@zcode-official'), findsOneWidget);
    expect(_card('Glyph@zcode-official'), findsNothing);

    // The reference's own message, settings.plugins.store.viewMore:
    // "{count, plural, =0{See {names}} other{See {names}, and {count} more}}",
    // with the first two hidden names and common.listSeparator between them.
    final toggle = find.byKey(
      const ValueKey('store-more-category:productivity'),
    );
    expect(toggle, findsOneWidget);
    expect(find.text('See Glyph, Harbor, and 2 more'), findsOneWidget);

    await t.tap(toggle);
    await t.pumpAndSettle();
    expect(_card('Journal@zcode-official'), findsOneWidget);
    expect(find.text('Show less'), findsOneWidget);
    expect(find.text('See Glyph, Harbor, and 2 more'), findsNothing);
  });

  // 8x8 two-tone PNG: left half deep blue, right half sand. Small on purpose -
  // the band crops it to cover, so all a golden needs is two colours that
  // cannot be mistaken for the gradient behind them.
  final _heroPng = base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAABLbSncAAAAFklEQVR4nGOQtsqGo5uLo+GIYWhJAACWmVLhrLgj+wAAAABJRU5ErkJggg==',
  );

  testWidgets('the hero band draws the listing banner and enlarges it', (
    t,
  ) async {
    debugStoreHeroImageProvider = (url) => MemoryImage(_heroPng);
    addTearDown(() => debugStoreHeroImageProvider = null);
    await _openStore(t, _ctl());
    await t.tap(_cardFirst('Documents@zcode-official'));
    await t.pumpAndSettle();

    // The banner is drawn behind the capsules, from an https url only.
    expect(find.byKey(const ValueKey('store-hero-image')), findsOneWidget);

    await t.tap(find.byKey(const ValueKey('store-hero-preview')));
    await t.pumpAndSettle();
    expect(find.byType(Dialog), findsOneWidget);
    expect(
      find.descendant(of: find.byType(Dialog), matching: find.byType(Image)),
      findsOneWidget,
    );
  });

  testWidgets('a plain-http banner is refused, so the band is capsules only', (
    t,
  ) async {
    final seen = <String>[];
    debugStoreHeroImageProvider = (url) {
      seen.add(url);
      return MemoryImage(_heroPng);
    };
    addTearDown(() => debugStoreHeroImageProvider = null);
    await _openStore(t, _ctl());
    await t.tap(_cardFirst('PDF@zcode-official'));
    await t.pumpAndSettle();

    expect(find.byKey(const ValueKey('store-hero-image')), findsNothing);
    // Nothing asked the loader for the insecure url.
    expect(seen.where((u) => u.contains('insecure.example.com')), isEmpty);
  });

  testWidgets('golden: store detail with the listing banner, en dark 390', (
    t,
  ) async {
    debugStoreHeroImageProvider = (url) => MemoryImage(_heroPng);
    addTearDown(() => debugStoreHeroImageProvider = null);
    final c = _ctl();
    c.onPluginTry = (item, prompt) async {};
    c.onLaunchUrl = (url) async {};
    await _openStore(t, c);
    await t.tap(_cardFirst('Documents@zcode-official'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_detail_hero_en_dark_390.png'),
    );
  });

  testWidgets('golden: store hero enlarged, en dark 390', (t) async {
    debugStoreHeroImageProvider = (url) => MemoryImage(_heroPng);
    addTearDown(() => debugStoreHeroImageProvider = null);
    final c = _ctl();
    c.onPluginTry = (item, prompt) async {};
    await _openStore(t, c);
    await t.tap(_cardFirst('Documents@zcode-official'));
    await t.pumpAndSettle();
    await t.tap(find.byKey(const ValueKey('store-hero-preview')));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_hero_preview_en_dark_390.png'),
    );
  });

  testWidgets('golden: long category collapsed, en dark 390', (t) async {
    await _openStore(t, _collapseCtl(), size: const Size(390, 1500));
    await t.tap(find.text('Show less'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_collapsed_en_dark_390.png'),
    );
  });

  testWidgets('golden: long category expanded, en dark 390', (t) async {
    await _openStore(t, _collapseCtl(), size: const Size(390, 1500));
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_expanded_en_dark_390.png'),
    );
  });

  testWidgets('golden: store list, en dark 390', (t) async {
    await _openStore(t, _ctl());
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_en_dark_390.png'),
    );
  });

  testWidgets('golden: store detail, en dark 390', (t) async {
    final c = _ctl();
    // Wired, so the page shows what it shows in the app: Try now and the
    // example-prompt band.
    c.onPluginTry = (item, prompt) async {};
    c.onLaunchUrl = (url) async {};
    await _openStore(t, c);
    await t.tap(_cardFirst('Documents@zcode-official'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_detail_en_dark_390.png'),
    );
  });

  testWidgets('golden: store list, ar dark 390 (RTL)', (t) async {
    await _openStore(t, _ctl(), rtl: true);
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_ar_dark_390.png'),
    );
  });

  testWidgets('golden: store personal segment, en dark 390', (t) async {
    await _openStore(t, _ctl());
    await t.tap(find.text('Personal'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_personal_en_dark_390.png'),
    );
  });

  testWidgets('review section shows what a plugin ships and allows it', (
    t,
  ) async {
    final c = _ctl();
    c.update((s) {
      s.pluginReviewPending = [
        pluginReviewItemFromPending({
          'id': 'acme@inline',
          'executable': {
            'hooks': false,
            'mcpServers': ['db', 'cache'],
            'scripts': [],
          },
        }),
      ];
      s.pluginReviewAllowed = {
        'old@inline': {'hooks'},
      };
    });
    final calls = <String>[];
    var refreshed = 0;
    c.onPluginReviewRefresh = () async {
      refreshed++;
    };
    c.onPluginAllow = (id, kind, allow) async {
      calls.add('$id/$kind/$allow');
      return null;
    };
    await _openStore(t, c);
    expect(find.text('Awaiting review'), findsOneWidget);
    expect(
      find.textContaining(
        'This plugin ships 2 MCP servers (db, cache), awaiting your review',
      ),
      findsOneWidget,
    );
    expect(find.text('Approved'), findsWidgets);
    expect(refreshed, 1, reason: 'the page asks the host once, on open');
    // This plugin ships MCP servers only, so it offers exactly one decision.
    expect(find.byType(ReevSwitch), findsOneWidget);
    expect(
      _groupCount('Awaiting review', '1 item'),
      findsOneWidget,
      reason: 'the header counts the rows under it, and there is one',
    );
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();
    expect(calls, ['acme@inline/mcp/true']);
  });

  testWidgets('review section is absent when the host did not wire it', (
    t,
  ) async {
    final c = _ctl();
    await _openStore(t, c);
    expect(find.text('Awaiting review'), findsNothing);
    expect(find.text('Approved'), findsNothing);
    expect(find.byType(ReevSwitch), findsNothing);
  });

  testWidgets('review header counts the rows it shows, not the plugins', (
    t,
  ) async {
    final c = _ctl();
    c.update((s) {
      s.pluginReviewPending = [
        pluginReviewItemFromPending({
          'id': 'acme@inline',
          'executable': {
            'hooks': true,
            'mcpServers': ['db'],
            'scripts': [],
          },
        }),
        pluginReviewItemFromPending({
          'id': 'beta@inline',
          'executable': {
            'hooks': false,
            'mcpServers': [],
            'scripts': ['build.sh'],
          },
        }),
      ];
    });
    await _openStore(t, c);
    // Two plugins, three component kinds between them: three rows, and a header
    // that agrees with what is on screen instead of counting plugins.
    expect(find.byType(ReevSwitch), findsNWidgets(3));
  });
}
