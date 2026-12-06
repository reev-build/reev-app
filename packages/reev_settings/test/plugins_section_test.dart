import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:reev_design/reev_design.dart' show ReevSwitch;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The real-data proof here drives the exact backend payload shapes
/// through the shipping mapping (pluginItemFromOverview, the function
/// shell/plugins_settings_hub.dart calls):
///
/// - plugins/overview installedPlugins entries (reev-extensions
///   plugins_agent.rs installed_summary): {id "name@marketplace", name,
///   marketplace, enabled, scope, installPath, version?, description?,
///   installedAt?, updateStatus, latestVersion?}
List<PluginItem> _livePlugins() {
  final rows = [
    {
      'id': 'docs-helper@zcode-official',
      'name': 'Docs Helper',
      'marketplace': 'zcode-official',
      'enabled': true,
      'scope': 'user',
      'installPath': '/home/u/.reev/plugins/zcode-official/docs-helper',
      'version': '0.9.2',
      'description': 'Search and cite documentation.',
      'installedAt': '2026-11-20T09:30:00Z',
      'updateStatus': 'update-available',
      'latestVersion': '1.0.0',
    },
    {
      'id': 'design-review@zcode-official',
      'name': 'Design Review',
      'marketplace': 'zcode-official',
      'enabled': false,
      'scope': 'workspace',
      'installPath': '/home/u/work/proj/.reev/plugins/design-review',
      'version': '2.1.0',
      'installedAt': '2026-10-02T12:00:00Z',
      'updateStatus': 'none',
    },
  ];
  return [for (final e in rows) pluginItemFromOverview(e)];
}

SettingsController _ctl() {
  final c = SettingsController.fixture();
  c.update((s) => s.plugins = _livePlugins());
  return c;
}

void main() {
  group('pluginItemFromOverview (plugins/overview shape)', () {
    test('maps every carried field', () {
      final i = _livePlugins()[0];
      expect(i.id, 'docs-helper@zcode-official');
      expect(i.name, 'Docs Helper');
      expect(i.version, '0.9.2');
      expect(i.enabled, isTrue);
      expect(i.marketplace, 'zcode-official');
      expect(i.scope, 'user');
      expect(i.installedAt, '2026-11-20T09:30:00Z');
      expect(i.installPath, contains('docs-helper'));
    });
    test('update-available carries latestVersion into updateTo', () {
      expect(_livePlugins()[0].updateTo, '1.0.0');
      expect(_livePlugins()[1].updateTo, isNull);
    });
    test('unknown scope falls back to user; missing optionals stay empty', () {
      final i = pluginItemFromOverview({
        'id': 'x@m',
        'name': 'X',
        'marketplace': 'm',
        'enabled': true,
        'scope': 'elsewhere',
        'installPath': '/p',
        'updateStatus': 'none',
      });
      expect(i.scope, 'user');
      expect(i.version, '');
      expect(i.description, isNull);
      expect(i.updateTo, isNull);
    });
    test('name falls back to the id when empty', () {
      expect(pluginItemFromOverview({'id': 'only@m', 'enabled': true}).name,
          'only@m');
    });
  });

  testWidgets('rows carry avatar, version badge, update badge, switch',
      (t) async {
    final c = _ctl();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    expect(find.text('Docs Helper'), findsOneWidget);
    expect(find.text('Design Review'), findsOneWidget);
    expect(find.textContaining('v0.9.2'), findsOneWidget);
    expect(find.text('Update'), findsOneWidget);
    expect(find.text('Search and cite documentation.'), findsOneWidget);
    expect(find.byType(ReevSwitch), findsNWidgets(2));
  });

  testWidgets('switch toggles through the hook with the item and value',
      (t) async {
    final c = _ctl();
    (PluginItem, bool)? got;
    c.onPluginToggle = (item, v) async {
      got = (item, v);
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.byType(ReevSwitch).first);
    await t.pumpAndSettle();
    expect(got?.$1.id, 'docs-helper@zcode-official');
    expect(got?.$2, isFalse);
  });

  testWidgets('a refused toggle goes back and shows the host reason',
      (t) async {
    final c = _ctl();
    c.onPluginToggle = (item, v) async => 'plugin not found';
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.byType(ReevSwitch).first);
    await t.pumpAndSettle();
    // The row says what the host said, not "service unavailable".
    expect(find.text('plugin not found'), findsOneWidget);
    // And the switch is back where it was, in the model and on screen.
    expect(c.plugins.first.enabled, isTrue);
    expect(
      t.widget<ReevSwitch>(find.byType(ReevSwitch).first).value,
      isTrue,
    );
  });

  testWidgets('search filters and re-filters after clearing', (t) async {
    final c = _ctl();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.enterText(find.byType(EditableText), 'design');
    await t.pumpAndSettle();
    expect(find.text('Design Review'), findsOneWidget);
    expect(find.text('Docs Helper'), findsNothing);
    await t.enterText(find.byType(EditableText), '');
    await t.pumpAndSettle();
    expect(find.text('Docs Helper'), findsOneWidget);
    expect(find.text('Design Review'), findsOneWidget);
  });

  testWidgets('row tap opens detail with the carried fields; back returns',
      (t) async {
    final c = _ctl();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Design Review'));
    await t.pumpAndSettle();
    expect(find.textContaining('v2.1.0'), findsOneWidget);
    expect(find.text('zcode-official'), findsOneWidget);
    expect(find.text('2026-10-02T12:00:00Z'), findsOneWidget);
    expect(find.textContaining('/home/u/work/proj'), findsOneWidget);
    expect(find.text('Uninstall'), findsOneWidget);
    await t.tap(find.byTooltip('Back'));
    await t.pumpAndSettle();
    expect(find.text('Docs Helper'), findsOneWidget);
  });

  testWidgets('uninstall asks, confirms through the hook, row leaves',
      (t) async {
    final c = _ctl();
    String? uninstalled;
    c.onPluginUninstall = (item) async {
      uninstalled = item.id;
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    await t.tap(find.text('Uninstall'));
    await t.pumpAndSettle();
    expect(find.textContaining('Uninstall Docs Helper?'), findsOneWidget);
    await t.tap(find.text('Uninstall').last);
    await t.pumpAndSettle();
    expect(uninstalled, 'docs-helper@zcode-official');
    expect(find.text('Docs Helper'), findsNothing);
    expect(find.text('Design Review'), findsOneWidget);
  });

  testWidgets('uninstall failure keeps the row and shows the error',
      (t) async {
    final c = _ctl();
    c.onPluginUninstall = (item) async => 'backend refused';
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    await t.tap(find.text('Uninstall'));
    await t.pumpAndSettle();
    await t.tap(find.text('Uninstall').last);
    await t.pumpAndSettle();
    expect(find.text('backend refused'), findsOneWidget);
    expect(find.text('Docs Helper'), findsOneWidget);
  });

  testWidgets('update button calls the update hook', (t) async {
    final c = _ctl();
    String? updated;
    c.onPluginUpdate = (item) async {
      updated = item.id;
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    await t.tap(find.textContaining('Update'));
    await t.pumpAndSettle();
    expect(updated, 'docs-helper@zcode-official');
  });

  testWidgets('the detail lists only the host warnings that name this plugin',
      (t) async {
    final c = _ctl();
    c.update(
      (s) => s.pluginDiagnostics = const [
        PluginDiagnosticItem(
          pluginId: 'docs-helper@zcode-official',
          code: 'plugin.skillsPathEmpty',
          message: 'Declared skills path scanned empty: skills/',
          severity: 'warning',
        ),
        PluginDiagnosticItem(
          pluginId: 'design-review@zcode-official',
          code: 'other',
          message: 'a warning about a different plugin',
          severity: 'warning',
        ),
        PluginDiagnosticItem(
          pluginId: 'docs-helper@zcode-official',
          code: 'hard',
          message: 'a hard error, not a note',
          severity: 'error',
        ),
      ],
    );
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    expect(find.text('Warnings'), findsOneWidget);
    // The host's sentence, verbatim, path and all.
    expect(
      find.text('Declared skills path scanned empty: skills/'),
      findsOneWidget,
    );
    // Another plugin's warning, and this plugin's error, stay out of it.
    expect(find.text('a warning about a different plugin'), findsNothing);
    expect(find.text('a hard error, not a note'), findsNothing);
  });

  testWidgets('empty list renders the empty state', (t) async {
    final c = SettingsController.fixture();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    expect(find.text('No plugins installed'), findsOneWidget);
  });

  testWidgets('golden: installed list, en dark 390', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: _ctl()),
      const Size(390, 844),
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_installed_en_dark_390.png'),
    );
  });

  testWidgets('golden: empty state, en dark 390', (t) async {
    await pumpAt(
      t,
      settingsApp(
          section: SettingsSectionId.plugin,
          controller: SettingsController.fixture()),
      const Size(390, 844),
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_empty_en_dark_390.png'),
    );
  });

  testWidgets('golden: detail view, en dark 390', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: _ctl()),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/plugins_detail_en_dark_390.png'),
    );
  });
  group('pluginComponentGroupsFromDescribe (plugins/describe shape)', () {
    test('reference kind order, empty groups dropped, count is items.length',
        () {
      final raw = [
        {
          'kind': 'skill',
          'count': 9,
          'items': [
            {'name': 'cite', 'description': 'cites docs'},
          ],
        },
        {'kind': 'hook', 'count': 3, 'items': <Object>[]},
        {
          'kind': 'agent',
          'items': [
            {'name': 'acme:reviewer'},
          ],
        },
        {'kind': 'mcp', 'count': 0, 'items': <Object>[]},
        {'kind': 'unknown'},
        {'kind': '', 'items': [
          {'name': 'nameless-kind'},
        ]},
      ];
      final g = pluginComponentGroupsFromDescribe(raw);
      expect([for (final x in g) x.kind], ['agent', 'skill']);
      // The host's own count field is not trusted over the items it sent.
      expect(g[1].count, 1);
      expect(g[1].items.single.description, 'cites docs');
      expect(g[0].items.single.description, isNull);
    });
  });

  testWidgets('detail reads components on open; the second open costs nothing',
      (t) async {
    final c = _ctl();
    var calls = 0;
    c.onPluginDescribe = (id) async {
      calls++;
      return pluginComponentGroupsFromDescribe([
        {
          'kind': 'agent',
          'items': [
            {'name': 'docs-helper:cite', 'description': 'cites the docs'},
          ],
        },
        {
          'kind': 'skill',
          'items': [
            {'name': 'cite-docs'},
          ],
        },
        {'kind': 'hook', 'items': <Object>[]},
      ]);
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    // Nothing is read while the list is up.
    expect(find.text('Components'), findsNothing);
    expect(calls, 0);
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('Components'), findsOneWidget);
    // Scoped to the card. The detail carries labels of its own - it has a
    // second "Skills" of its own - so a bare finder matches two widgets and
    // reads as a duplicate row. Expecting two would encode that collision as
    // correct; scoping says which one this test is about.
    final card = find.byType(PluginComponentGroups);
    expect(card, findsOneWidget);
    Finder inCard(String s) =>
        find.descendant(of: card, matching: find.text(s));
    expect(inCard('Agents'), findsOneWidget);
    expect(inCard('Skills'), findsOneWidget);
    // A kind the host did not report is absent, not drawn at zero.
    expect(inCard('Hooks'), findsNothing);
    expect(inCard('docs-helper:cite'), findsOneWidget);
    expect(inCard('cites the docs'), findsOneWidget);
    expect(t.getTopLeft(inCard('Agents')).dy,
        lessThan(t.getTopLeft(inCard('Skills')).dy));
    await t.tap(find.byTooltip('Back'));
    await t.pumpAndSettle();
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(find.text('docs-helper:cite'), findsOneWidget);
  });

  testWidgets('a plugin with no components says so', (t) async {
    final c = _ctl();
    c.onPluginDescribe = (id) async => const <PluginComponentGroup>[];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    expect(find.text('Components'), findsOneWidget);
    expect(find.text('No components'), findsOneWidget);
  });

  testWidgets('a failed read shows the host reason and reopening retries',
      (t) async {
    final c = _ctl();
    var calls = 0;
    c.onPluginDescribe = (id) async {
      calls++;
      throw 'plugins/describe: unknown plugin $id';
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.plugin, controller: c),
      const Size(390, 844),
    );
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    expect(calls, 1);
    expect(find.textContaining('unknown plugin'), findsOneWidget);
    // A failure is not cached: the second open asks again.
    await t.tap(find.byTooltip('Back'));
    await t.pumpAndSettle();
    await t.tap(find.text('Docs Helper'));
    await t.pumpAndSettle();
    expect(calls, 2);
  });
}
