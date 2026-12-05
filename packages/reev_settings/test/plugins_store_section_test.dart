import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, TextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// Real plugins/overview payload shapes (plugins_agent.rs overview:262,
/// available summary:252, marketplace summary:176) through the shipping
/// mappers the app glue calls. Names are deliberately distinct from the
/// old placeholder fixtures.
/// The count on one titled group's header, scoped so the other groups' counts on
/// the same page cannot satisfy the finder.
Finder _groupCount(String title, String count) => find.descendant(
  of: find.ancestor(
    of: find.text(title),
    matching: find.byType(SettingsResourceGroup),
  ),
  matching: find.text(count),
);

SettingsController _ctl() {
  final c = SettingsController.fixture();
  c.update((s) {
    s.availablePlugins = [
      storePluginItemFromOverview({
        'id': 'Polaris Theme Pack@quasar-plugins',
        'name': 'Polaris Theme Pack',
        'marketplace': 'quasar-plugins',
        'installed': false,
        'description': 'Midnight themes for the editor.',
        'version': '3.2.0',
      }),
      storePluginItemFromOverview({
        'id': 'Ledger Export@quasar-plugins',
        'name': 'Ledger Export',
        'marketplace': 'quasar-plugins',
        'installed': true,
        'description': 'Export session ledgers to CSV.',
        'version': '1.0.4',
      }),
      storePluginItemFromOverview({
        'id': 'Harbor Deploy@harbor-tools',
        'name': 'Harbor Deploy',
        'marketplace': 'harbor-tools',
        'installed': false,
        'version': '0.8.1',
      }),
    ];
    s.marketplaces = [
      marketplaceFromOverview({
        'id': 'zcode-official',
        'name': 'ZCode Official',
        'source': 'https://cdn-zcode.z.ai/zcode/official-plugin/marketplace.json',
        'pluginCount': 0,
        'isOfficial': true,
      }),
      marketplaceFromOverview({
        'id': 'quasar-plugins',
        'name': 'Quasar Plugins',
        'source': 'https://example.com/quasar/marketplace.json',
        'pluginCount': 2,
        'refreshFailure': {'code': 'marketplace.refreshFailed'},
      }),
      marketplaceFromOverview({
        'id': 'harbor-tools',
        'name': 'Harbor Tools',
        'source': 'github:harbor/plugins',
        'pluginCount': 1,
      }),
    ];
  });
  return c;
}

Future<void> _openStore(WidgetTester t, SettingsController c) async {
  await pumpAt(
    t,
    settingsApp(section: SettingsSectionId.plugin, controller: c),
    const Size(390, 844),
  );
  await t.tap(find.text('Browse plugins'));
  await t.pumpAndSettle();
}

void main() {
  group('storePluginItemFromOverview / marketplaceFromOverview', () {
    test('map the overview shapes', () {
      final c = _ctl();
      expect(c.availablePlugins[0].id, 'Polaris Theme Pack@quasar-plugins');
      expect(c.availablePlugins[0].version, '3.2.0');
      expect(c.availablePlugins[1].installed, isTrue);
      expect(c.marketplaces[0].official, isTrue);
      expect(c.marketplaces[1].refreshFailed, isTrue);
      expect(c.marketplaces[1].pluginCount, 2);
      expect(c.marketplaces[2].source, 'github:harbor/plugins');
    });
    test('missing optionals stay empty', () {
      final m = marketplaceFromOverview({'id': 'x'});
      expect(m.name, 'x');
      expect(m.source, '');
      expect(m.pluginCount, 0);
      expect(m.official, isFalse);
      expect(m.refreshFailed, isFalse);
    });
  });

  testWidgets('browse entry opens the store; groups by marketplace',
      (t) async {
    final c = _ctl();
    await _openStore(t, c);
    expect(find.text('Browse all plugins'), findsOneWidget);
    expect(find.text('Quasar Plugins'), findsOneWidget);
    expect(find.text('Harbor Tools'), findsOneWidget);
    expect(find.text('Polaris Theme Pack'), findsOneWidget);
    expect(find.text('Get'), findsNWidgets(2));
    expect(find.text('Installed'), findsOneWidget);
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

  testWidgets('Get calls the install hook; failure shows the error',
      (t) async {
    final c = _ctl();
    String? installed;
    c.onPluginInstall = (item) async {
      installed = item.id;
      return null;
    };
    await _openStore(t, c);
    final polarisRow = find.ancestor(
      of: find.text('Polaris Theme Pack'),
      matching: find.byType(SettingsResourceRow),
    );
    await t.tap(find.descendant(of: polarisRow, matching: find.text('Get')));
    await t.pumpAndSettle();
    expect(installed, 'Polaris Theme Pack@quasar-plugins');

    c.onPluginInstall = (item) async => 'install failed';
    await t.tap(find.descendant(of: polarisRow, matching: find.text('Get')));
    await t.pumpAndSettle();
    expect(find.text('install failed'), findsOneWidget);
  });

  testWidgets('search filters the store', (t) async {
    final c = _ctl();
    await _openStore(t, c);
    await t.enterText(find.byType(EditableText).first, 'harbor');
    await t.pumpAndSettle();
    expect(find.text('Harbor Deploy'), findsOneWidget);
    expect(find.text('Polaris Theme Pack'), findsNothing);
  });

  testWidgets('detail view carries fields and Get', (t) async {
    final c = _ctl();
    c.onPluginInstall = (item) async => null;
    await _openStore(t, c);
    await t.tap(find.text('Polaris Theme Pack'));
    await t.pumpAndSettle();
    expect(find.text('Midnight themes for the editor.'), findsOneWidget);
    expect(find.text('quasar-plugins'), findsOneWidget);
    expect(find.text('Get'), findsOneWidget);
  });

  testWidgets('sources sheet: official locked, refresh and remove call hooks',
      (t) async {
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
    expect(find.text('Official'), findsOneWidget);
    expect(find.text('Quasar Plugins'), findsWidgets);
    // Two remove buttons (official has none) and three refresh buttons.
    expect(find.byTooltip('Remove this marketplace'), findsNWidgets(2));
    expect(find.byTooltip('Refresh this marketplace'), findsNWidgets(3));
    await t.tap(find.byTooltip('Refresh this marketplace').first);
    await t.pumpAndSettle();
    expect(refreshed, 'zcode-official');
    await t.tap(find.byTooltip('Remove this marketplace').first);
    await t.pumpAndSettle();
    expect(removed, 'quasar-plugins');
  });

  testWidgets('sources sheet: add calls the add hook with the source',
      (t) async {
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
        find.byType(TextField).last, 'https://example.com/m/marketplace.json');
    await t.tap(find.text('Add marketplace'));
    await t.pumpAndSettle();
    expect(added, 'https://example.com/m/marketplace.json');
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
    await _openStore(t, c);
    await t.tap(find.text('Polaris Theme Pack'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_store_detail_en_dark_390.png'),
    );
  });
  testWidgets('review section shows what a plugin ships and allows it',
      (t) async {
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
          'This plugin ships 2 MCP servers (db, cache), awaiting your review'),
      findsOneWidget,
    );
    expect(find.text('Approved'), findsWidgets);
    expect(refreshed, 1, reason: 'the page asks the host once, on open');
    // This plugin ships MCP servers only, so it offers exactly one decision.
    expect(find.byType(ReevSwitch), findsOneWidget);
    expect(_groupCount('Awaiting review', '1 item'), findsOneWidget,
        reason: 'the header counts the rows under it, and there is one');
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();
    expect(calls, ['acme@inline/mcp/true']);
  });

  testWidgets('review section is absent when the host did not wire it',
      (t) async {
    final c = _ctl();
    await _openStore(t, c);
    expect(find.text('Awaiting review'), findsNothing);
    expect(find.text('Approved'), findsNothing);
    expect(find.byType(ReevSwitch), findsNothing);
  });

  testWidgets('review header counts the rows it shows, not the plugins',
      (t) async {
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
    expect(_groupCount('Awaiting review', '3 items'), findsOneWidget);
    expect(_groupCount('Awaiting review', '2 items'), findsNothing);
  });
}
