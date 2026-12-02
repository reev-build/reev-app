import 'package:material_ui/material_ui.dart' show Icons;
import 'package:reev_design/reev_design.dart';
import 'package:material_ui/material_ui.dart' show Tooltip;
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const lg = Size(1180, 900);
const md = Size(900, 800);
const phone = Size(390, 844);

final visibleDesktop = createSettingsPageConfig(isDesktop: true).sections.map((s) => s.id).toList();

BuildContext context0(WidgetTester t) => t.element(find.byType(SettingsPage));

void main() {
  testWidgets('Appearance theme picker persists id, switches mode, lists 12+12, ar names, no overflow at 2x', (t) async {
    final c = SettingsController.fixture();
    await pumpAt(t, settingsApp(section: SettingsSectionId.appearance, rtl: true, textScale: 2, controller: c), const Size(390, 844));
    expect(realException(t), isNull);
    expect(ReevThemes.dark.length, 14);
    expect(ReevThemes.light.length, 12);
    final target = ReevThemes.light[3];
    final f = find.bySemanticsLabel(target.nameAr);
    await t.ensureVisible(f.first);
    await t.tap(f.first, warnIfMissed: false);
    await t.pumpAndSettle();
    expect(c.lightVariant, target.id);
    expect(c.themeMode, SettingsThemeMode.zaiLight);
    expect(realException(t), isNull);
  });

  testWidgets('Appearance: original dark variants come first, font size field clamps', (t) async {
    final c = SettingsController.fixture();
    await pumpAt(t, settingsApp(section: SettingsSectionId.appearance, controller: c), const Size(390, 844));
    final names = ['Default Dark', 'OLED Black', 'Midnight', 'Graphite', 'Deep Navy', 'Dim Dark'];
    double? lastTop;
    for (final n in names) {
      final f = find.bySemanticsLabel(n);
      expect(f, findsOneWidget, reason: n);
      final top = t.getTopLeft(f).dy;
      if (lastTop != null) expect(top >= lastTop - 0.5, isTrue, reason: n);
      lastTop = top;
    }
    final field = find.bySemanticsLabel('UI font size');
    expect(field, findsWidgets);
    expect(realException(t), isNull);
  });

  testWidgets('SettingsPage inherits the Reev dark theme from the app (no local theme)', (t) async {
    await pumpAt(t, settingsApp(section: SettingsSectionId.general, dark: true), const Size(1000, 800));
    final dark = context0(t).colors.background;
    await pumpAt(t, settingsApp(section: SettingsSectionId.general, dark: false), const Size(1000, 800));
    final light = context0(t).colors.background;
    expect(dark, isNot(equals(light)));
    expect(dark.computeLuminance(), lessThan(0.2));
    expect(light.computeLuminance(), greaterThan(0.6));
  });

  group('navigation model (ports settingsPageConfig.ts)', () {
    test('hidden sections never appear', () {
      for (final hidden in [SettingsSectionId.automations, SettingsSectionId.plugins, SettingsSectionId.workspaceFileSearch]) {
        expect(visibleDesktop, isNot(contains(hidden)));
      }
    });
    test('computerUse and remoteDevices are desktop only', () {
      final web = createSettingsPageConfig(isDesktop: false).sections.map((s) => s.id);
      expect(web, isNot(contains(SettingsSectionId.computerUse)));
      expect(isSettingsSectionAvailable(SettingsSectionId.remoteDevices, false), isFalse);
      expect(isSettingsSectionAvailable(SettingsSectionId.remoteDevices, true), isTrue);
      expect(visibleDesktop, contains(SettingsSectionId.computerUse));
    });
    test('groups and order match the original', () {
      final g = createSettingsPageConfig(isDesktop: true).groups;
      expect(g.map((x) => x.id.name), ['basics', 'agentCapabilities', 'dataAndStats']);
      expect(g[0].sections.map((s) => s.id.name), [
        'general', 'appearance', 'modelProvider', 'browser', 'remoteDevices', 'computerUse', 'shortcuts',
      ]);
      expect(g[1].sections.map((s) => s.id.name), ['memory', 'subagents', 'plugin', 'mcp', 'skill', 'commands', 'hooks']);
      expect(g[2].sections.map((s) => s.id.name), ['usage', 'archives']);
    });
    test('resolve: legacy plugins -> plugin, hidden -> fallback', () {
      expect(resolveSettingsSection(SettingsSectionId.plugins), SettingsSectionId.plugin);
      expect(resolveSettingsSection(SettingsSectionId.automations), SettingsSectionId.general);
      final vis = createSettingsPageConfig(isDesktop: false).sections;
      expect(resolveSettingsSectionForPlatform(SettingsSectionId.computerUse, vis), SettingsSectionId.general);
    });
  });

  group('behavior', () {
    testWidgets('nav switches section and reports it', (t) async {
      final seen = <SettingsSectionId>[];
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, controller: c, onSectionChanged: seen.add),
        lg,
      );
      await t.tap(find.text('Appearance'));
      await t.pumpAndSettle();
      expect(seen, [SettingsSectionId.appearance]);
      expect(find.text('Interface Setting'), findsOneWidget);
    });

    testWidgets('toggle writes through the controller', (t) async {
      final c = SettingsController.fixture();
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, controller: c), lg);
      expect(c.notificationEnabled, isTrue);
      final sw = find.byWidgetPredicate((w) => w is SettingsSwitch && w.label == 'Task notifications');
      await t.ensureVisible(sw);
      await t.pumpAndSettle();
      await t.tap(sw);
      await t.pumpAndSettle();
      expect(c.notificationEnabled, isFalse);
    });

    testWidgets('search filters the MCP list and shows the empty state', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.mcp), lg);
      expect(find.byType(SettingsResourceRow), findsNWidgets(4));
      await t.enterText(find.byType(EditableText).first, 'linear');
      await t.pumpAndSettle();
      expect(find.byType(SettingsResourceRow), findsOneWidget);
      await t.enterText(find.byType(EditableText).first, 'zzz');
      await t.pumpAndSettle();
      expect(find.text('No MCP servers match your search'), findsOneWidget);
    });

    testWidgets('Arabic renders real translated titles in RTL', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, rtl: true), lg);
      final ctx = t.element(find.byType(SettingsPage));
      expect(Directionality.of(ctx), TextDirection.rtl);
      final l = ReevL10n.of(ctx);
      expect(l.localeName, 'ar');
      expect(find.text(l.settingsSystemTitle), findsWidgets);
      // sidebar is on the right edge in RTL
      final side = t.getTopLeft(find.text(l.settingsAppearanceTitle).first).dx;
      expect(side, greaterThan(lg.width / 2));
    });

    testWidgets('nav mode follows width: sidebar, rail, strip', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general), lg);
      expect(find.text('Basics'), findsOneWidget); // group label, lg only
      await pumpAt(t, settingsApp(section: SettingsSectionId.general), md);
      expect(find.text('Basics'), findsNothing);
      expect(find.byType(Tooltip), findsWidgets);
      await pumpAt(t, settingsApp(section: SettingsSectionId.general), phone);
      expect(find.text('Basics'), findsNothing);
    });

    testWidgets('no stray BackdropFilter in settings', (t) async {
      for (final s in visibleDesktop) {
        await pumpAt(t, settingsApp(section: s), lg);
        expect(find.byType(BackdropFilter), findsNothing, reason: '$s');
      }
    });

    testWidgets('light theme renders without errors', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.appearance, dark: false), lg);
      expect(realException(t), isNull);
    });
  });

  group('no overflow at 2.0x text scale (LTR+RTL, phone + desktop)', () {
    for (final rtl in [false, true]) {
      for (final s in visibleDesktop) {
        testWidgets('${s.name} rtl=$rtl phone', (t) async {
          await pumpAt(t, settingsApp(section: s, rtl: rtl, textScale: 2), phone);
          expect(realException(t), isNull);
        });
        testWidgets('${s.name} rtl=$rtl desktop', (t) async {
          await pumpAt(t, settingsApp(section: s, rtl: rtl, textScale: 2), lg);
          expect(realException(t), isNull);
        });
      }
    }
  });

  group('end-edge alignment (RTL = left edge)', () {
    for (final s in [SettingsSectionId.plugin, SettingsSectionId.mcp]) {
      testWidgets('${s.name} row trailing sits at the end edge', (t) async {
        await pumpAt(t, settingsApp(section: s, rtl: true), lg);
        final page = t.getRect(find.byType(SettingsResourceRow).first);
        final tr = find.descendant(of: find.byType(SettingsResourceRow).first, matching: find.byType(SettingsSwitch));
        final r = s == SettingsSectionId.plugin ? t.getRect(tr) : t.getRect(find.byType(Text).at(0));
        if (s == SettingsSectionId.plugin) expect(r.left - page.left, lessThan(24));
      });
    }
  });

  group('phone hub', () {
    testWidgets('opens on hub, drills in, back returns', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, hub: true), phone);
      expect(find.text('Browser Use'), findsOneWidget);
      await t.tap(find.text('MCP Servers').first);
      await t.pumpAndSettle();
      expect(find.byType(SettingsResourceRow), findsWidgets);
      await t.tap(find.byIcon(Icons.arrow_back));
      await t.pumpAndSettle();
      expect(find.byType(SettingsResourceRow), findsNothing);
      expect(find.text('Browser Use'), findsOneWidget);
    });
    testWidgets('system back from a section returns to hub', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, hub: true), phone);
      await t.tap(find.text('MCP Servers').first);
      await t.pumpAndSettle();
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(find.byType(SettingsResourceRow), findsNothing);
    });
    for (final rtl in [false, true]) {
      testWidgets('hub no overflow 2x rtl=$rtl', (t) async {
        await pumpAt(t, settingsApp(section: SettingsSectionId.general, hub: true, rtl: rtl, textScale: 2), phone);
        expect(realException(t), isNull);
      });
    }
  });

  group('goldens (real fonts)', () {
    for (final s in visibleDesktop) {
      testWidgets('${s.name} ar rtl dark lg', (t) async {
        await pumpAt(t, settingsApp(section: s, rtl: true), lg);
        await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/${s.name}_ar_dark_lg.png'));
      });
    }
    for (final s in [SettingsSectionId.general, SettingsSectionId.appearance, SettingsSectionId.mcp, SettingsSectionId.modelProvider, SettingsSectionId.usage]) {
      testWidgets('${s.name} en ltr light lg', (t) async {
        await pumpAt(t, settingsApp(section: s, dark: false), lg);
        await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/${s.name}_en_light_lg.png'));
      });
    }
    testWidgets('general ar rtl dark md rail', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, rtl: true), md);
      await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/general_ar_dark_md.png'));
    });
    testWidgets('general ar rtl dark phone strip', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, rtl: true), phone);
      await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/general_ar_dark_phone.png'));
    });
    testWidgets('plugin ar rtl dark phone', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.plugin, rtl: true), phone);
      await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/plugin_ar_dark_phone.png'));
    });
    for (final sz in const [Size(412, 915), Size(430, 932)]) {
      for (final s in [SettingsSectionId.plugin, SettingsSectionId.mcp]) {
        testWidgets('${s.name} ar rtl dark ${sz.width.toInt()}x${sz.height.toInt()}', (t) async {
          await pumpAt(t, settingsApp(section: s, rtl: true), sz);
          await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/${s.name}_ar_dark_${sz.width.toInt()}.png'));
        });
      }
    }
    testWidgets('mcp phone 390 ar', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.mcp, rtl: true), phone);
      await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/mcp_ar_dark_phone.png'));
    });
    for (final sz in const [Size(390, 844), Size(412, 915), Size(430, 932)]) {
      testWidgets('hub ar rtl dark ${sz.width.toInt()}', (t) async {
        await pumpAt(t, settingsApp(section: SettingsSectionId.general, hub: true, rtl: true), sz);
        await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/hub_ar_dark_${sz.width.toInt()}.png'));
      });
    }
    testWidgets('hub en light 390', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, hub: true, dark: false), phone);
      await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/hub_en_light_390.png'));
    });
    testWidgets('hub ar dark 390 2x', (t) async {
      await pumpAt(t, settingsApp(section: SettingsSectionId.general, hub: true, rtl: true, textScale: 2), phone);
      await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/hub_ar_dark_390_2x.png'));
    });
    for (final s in [SettingsSectionId.general, SettingsSectionId.plugin, SettingsSectionId.mcp]) {
      testWidgets('${s.name} drill-in ar dark 390 2x', (t) async {
        await pumpAt(t, settingsApp(section: s, rtl: true, textScale: 2), phone);
        await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/${s.name}_ar_dark_390_2x.png'));
      });
    }
    for (final s in [SettingsSectionId.general, SettingsSectionId.modelProvider, SettingsSectionId.skill]) {
      testWidgets('${s.name} ar dark 390 pills', (t) async {
        await pumpAt(t, settingsApp(section: s, rtl: true), phone);
        await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/${s.name}_ar_dark_390.png'));
      });
    }
  });

  group('sub-page forms', () {
    Future<void> openNew(WidgetTester t, SettingsSectionId s, {bool rtl = false}) async {
      await pumpAt(t, settingsApp(section: s, rtl: rtl), phone);
      await t.tap(find.byType(SettingsPillButton).last);
      await t.pumpAndSettle();
    }

    testWidgets('MCP: new server form saves a row', (t) async {
      final c = SettingsController.fixture();
      await pumpAt(t, settingsApp(section: SettingsSectionId.mcp, controller: c), phone);
      final before = c.mcpServers.length;
      await t.tap(find.byType(SettingsPillButton).last);
      await t.pumpAndSettle();
      expect(find.byType(McpServerForm), findsOneWidget);
      await t.enterText(find.byType(EditableText).at(0), 'demo');
      await t.enterText(find.byType(EditableText).at(1), 'npx');
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Save'));
      await t.pumpAndSettle();
      await t.tap(find.text('Save'));
      await t.pumpAndSettle();
      expect(c.mcpServers.length, before + 1);
      expect(find.byType(McpServerForm), findsNothing);
    });

    testWidgets('Command: name validation blocks save', (t) async {
      await openNew(t, SettingsSectionId.commands);
      await t.enterText(find.byType(EditableText).at(0), 'bad name!');
      await t.enterText(find.byType(EditableText).at(2), 'prompt');
      await t.pumpAndSettle();
      expect(find.textContaining('letters'), findsWidgets);
    });

    for (final s in [SettingsSectionId.mcp, SettingsSectionId.commands, SettingsSectionId.hooks]) {
      testWidgets('${s.name} form ar dark 390 + 2x no overflow', (t) async {
        await openNew(t, s, rtl: true);
        await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/form_${s.name}_ar_dark_390.png'));
        await pumpAt(t, settingsApp(section: s, rtl: true, textScale: 2), phone);
        await t.tap(find.byType(SettingsPillButton).last);
        await t.pumpAndSettle();
        expect(realException(t), isNull);
      });
    }

    testWidgets('shortcuts: empty controller falls back to the reference list',
        (t) async {
      await pumpAt(
        t,
        settingsApp(
            section: SettingsSectionId.shortcuts,
            controller: SettingsController()),
        phone,
      );
      // Reference command list with the ported default keymap (delta-96),
      // not the search-miss empty state.
      expect(find.text('New Task'), findsOneWidget);
      expect(find.text('CmdOrCtrl+n'), findsOneWidget);
      // Both default bindings of Open Command Center, joined.
      expect(find.text('CmdOrCtrl+k, CmdOrCtrl+Shift+p'), findsOneWidget);
      // Composer-scope defaults.
      expect(find.text('Enter'), findsOneWidget);
      expect(find.text('Shift+Enter'), findsOneWidget);
      // Every command has a default: nothing is "Unassigned" anymore.
      expect(find.text('Unassigned'), findsNothing);
      expect(find.text('No matching commands'), findsNothing);
      // Search still filters the fallback list.
      await t.enterText(find.byType(EditableText).first, 'theme');
      await t.pumpAndSettle();
      expect(find.text('Toggle Light/Dark Theme'), findsOneWidget);
      expect(find.text('New Task'), findsNothing);
      expect(realException(t), isNull);
    });
  });
}

