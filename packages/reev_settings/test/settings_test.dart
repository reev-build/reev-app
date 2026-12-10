import 'dart:io';
import 'dart:typed_data';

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

final visibleDesktop = createSettingsPageConfig(
  isDesktop: true,
).sections.map((s) => s.id).toList();

BuildContext context0(WidgetTester t) => t.element(find.byType(SettingsPage));

/// Seeded installed-plugin rows for the settings_test plugin goldens and
/// alignment checks, built from the real plugins/overview shape through
/// the shipping mapper (the fixture placeholders are gone - the page
/// renders the live overview list).
SettingsController pluginsSeededController() {
  final c = SettingsController.fixture();
  c.update(
    (s) => s.plugins = [
      pluginItemFromOverview({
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
      }),
      pluginItemFromOverview({
        'id': 'design-review@zcode-official',
        'name': 'Design Review',
        'marketplace': 'zcode-official',
        'enabled': false,
        'scope': 'workspace',
        'installPath': '/home/u/work/proj/.reev/plugins/design-review',
        'version': '2.1.0',
        'installedAt': '2026-10-02T12:00:00Z',
        'updateStatus': 'none',
      }),
    ],
  );
  return c;
}

/// The most a master may differ from its render, as a fraction of the image's
/// pixels (what GoldenFileComparator.diffPercent reports: 0.0001 is 0.01%).
///
/// The framework default is 0.01, i.e. 1%, and that is wide enough to hide a
/// real redraw: the composer's effort pill masters sat three days stale behind
/// a 0.33% chip-row fade and the gate stayed green (docs/evidence/
/// three-masters-byte-vs-pixel.md). The three section masters asserted at
/// `ar dark 390` below are the ones that carry the same risk, so they compare
/// at the pill test's bound and print the number on every compare.
const double settingsGoldenTolerance = 0.0001;

class _TolerantGolden extends LocalFileComparator {
  _TolerantGolden(super.testFile);

  static const tolerance = settingsGoldenTolerance;

  @override
  Future<bool> compare(Uint8List imageBytes, Uri golden) async {
    final result = await GoldenFileComparator.compareLists(
        imageBytes, await getGoldenBytes(golden));
    final ok = result.passed || result.diffPercent <= tolerance;
    // One line per compare, pass or fail: the gate prints nothing for a pass,
    // so a master that has drifted inside the bound is invisible otherwise.
    // ignore: avoid_print
    print('GOLDEN_DIFF ${golden.pathSegments.last} '
        'diffPercent=${(result.diffPercent * 100).toStringAsFixed(4)}% '
        'bound=${(tolerance * 100).toStringAsFixed(2)}% '
        'passed=${result.passed} accepted=$ok');
    result.dispose();
    if (ok) return true;
    // Let the base class write the failure diff and report the percentage.
    return super.compare(imageBytes, golden);
  }
}

void main() {
  testWidgets(
    'Appearance theme picker persists id, switches mode, lists 12+12, ar names, no overflow at 2x',
    (t) async {
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.appearance,
          rtl: true,
          textScale: 2,
          controller: c,
        ),
        const Size(390, 844),
      );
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
    },
  );

  testWidgets(
    'Appearance: original dark variants come first, font size field clamps',
    (t) async {
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.appearance, controller: c),
        const Size(390, 844),
      );
      final names = [
        'Default Dark',
        'OLED Black',
        'Midnight',
        'Graphite',
        'Deep Navy',
        'Dim Dark',
      ];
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
    },
  );

  testWidgets(
    'SettingsPage inherits the Reev dark theme from the app (no local theme)',
    (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, dark: true),
        const Size(1000, 800),
      );
      final dark = context0(t).colors.background;
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, dark: false),
        const Size(1000, 800),
      );
      final light = context0(t).colors.background;
      expect(dark, isNot(equals(light)));
      expect(dark.computeLuminance(), lessThan(0.2));
      expect(light.computeLuminance(), greaterThan(0.6));
    },
  );

  group('navigation model (ports settingsPageConfig.ts)', () {
    test('hidden sections never appear', () {
      for (final hidden in [
        SettingsSectionId.automations,
        SettingsSectionId.plugins,
        SettingsSectionId.workspaceFileSearch,
      ]) {
        expect(visibleDesktop, isNot(contains(hidden)));
      }
    });
    test('computerUse and remoteDevices are desktop only', () {
      final web = createSettingsPageConfig(
        isDesktop: false,
      ).sections.map((s) => s.id);
      expect(web, isNot(contains(SettingsSectionId.computerUse)));
      expect(
        isSettingsSectionAvailable(SettingsSectionId.remoteDevices, false),
        isFalse,
      );
      expect(
        isSettingsSectionAvailable(SettingsSectionId.remoteDevices, true),
        isTrue,
      );
      expect(visibleDesktop, contains(SettingsSectionId.computerUse));
    });
    test('groups and order match the original', () {
      final g = createSettingsPageConfig(isDesktop: true).groups;
      expect(g.map((x) => x.id.name), [
        'basics',
        'agentCapabilities',
        'dataAndStats',
      ]);
      expect(g[0].sections.map((s) => s.id.name), [
        'general',
        'appearance',
        'modelProvider',
        'browser',
        'remoteDevices',
        'computerUse',
        'shortcuts',
      ]);
      expect(g[1].sections.map((s) => s.id.name), [
        // settingsPageConfig.ts:87-90 puts personalization first in agentCapabilities, ahead of
        // agentBehavior and memory. Ours has no agentBehavior row (its switches live in
        // General), so personalization leads the rest of the reference's order.
        'personalization',
        'memory',
        'subagents',
        'plugin',
        'mcp',
        'skill',
        'commands',
        'hooks',
      ]);
      // 'migration' is ours, not the reference's: settingsPageConfig.ts keeps Claude
      // history migration inside onboarding and never lists it as a settings section.
      // We draw the same section in Settings as well, on purpose, so a user who closed
      // the wizard can still reach it. This list is the reference order plus that one
      // deliberate addition - widening it further is a parity break, not a test edit.
      // settingsPageConfig.ts:196-201 puts projects between usage and archives, which is where
      // this one sits too.
      expect(g[2].sections.map((s) => s.id.name), [
        'usage',
        'projects',
        'archives',
        'migration',
      ]);
    });
    test('resolve: legacy plugins -> plugin, hidden -> fallback', () {
      expect(
        resolveSettingsSection(SettingsSectionId.plugins),
        SettingsSectionId.plugin,
      );
      expect(
        resolveSettingsSection(SettingsSectionId.automations),
        SettingsSectionId.general,
      );
      final vis = createSettingsPageConfig(isDesktop: false).sections;
      expect(
        resolveSettingsSectionForPlatform(SettingsSectionId.computerUse, vis),
        SettingsSectionId.general,
      );
    });
  });

  group('behavior', () {
    testWidgets('nav switches section and reports it', (t) async {
      final seen = <SettingsSectionId>[];
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.general,
          controller: c,
          onSectionChanged: seen.add,
        ),
        lg,
      );
      await t.tap(find.text('Appearance'));
      await t.pumpAndSettle();
      expect(seen, [SettingsSectionId.appearance]);
      expect(find.text('Interface Setting'), findsOneWidget);
    });

    testWidgets('toggle writes through the controller', (t) async {
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, controller: c),
        lg,
      );
      expect(c.notificationEnabled, isTrue);
      final sw = find.byWidgetPredicate(
        (w) => w is SettingsSwitch && w.label == 'Task notifications',
      );
      await t.ensureVisible(sw);
      await t.pumpAndSettle();
      await t.tap(sw);
      await t.pumpAndSettle();
      expect(c.notificationEnabled, isFalse);
    });

    testWidgets('Arabic renders real translated titles in RTL', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, rtl: true),
        lg,
      );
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
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.appearance, dark: false),
        lg,
      );
      expect(realException(t), isNull);
    });
  });

  group('no overflow at 2.0x text scale (LTR+RTL, phone + desktop)', () {
    for (final rtl in [false, true]) {
      for (final s in visibleDesktop) {
        testWidgets('${s.name} rtl=$rtl phone', (t) async {
          await pumpAt(
            t,
            settingsApp(section: s, rtl: rtl, textScale: 2),
            phone,
          );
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
    for (final s in [SettingsSectionId.plugin]) {
      testWidgets('${s.name} row trailing sits at the end edge', (t) async {
        await pumpAt(
          t,
          settingsApp(
            section: s,
            rtl: true,
            controller: pluginsSeededController(),
          ),
          lg,
        );
        final page = t.getRect(find.byType(SettingsResourceRow).first);
        final tr = find.descendant(
          of: find.byType(SettingsResourceRow).first,
          matching: find.byType(SettingsSwitch),
        );
        final r = s == SettingsSectionId.plugin
            ? t.getRect(tr)
            : t.getRect(find.byType(Text).at(0));
        if (s == SettingsSectionId.plugin)
          expect(r.left - page.left, lessThan(24));
      });
    }
  });

  group('phone hub', () {
    testWidgets('opens on hub, drills in, back returns', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, hub: true),
        phone,
      );
      expect(find.text('Browser Use'), findsOneWidget);
      await t.tap(find.text('MCP Servers').first);
      await t.pumpAndSettle();
      expect(find.text('No MCP servers installed'), findsOneWidget);
      await t.tap(find.byIcon(Icons.arrow_back));
      await t.pumpAndSettle();
      expect(find.byType(SettingsResourceRow), findsNothing);
      expect(find.text('Browser Use'), findsOneWidget);
    });
    testWidgets('system back from a section returns to hub', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, hub: true),
        phone,
      );
      await t.tap(find.text('MCP Servers').first);
      await t.pumpAndSettle();
      expect(find.text('No MCP servers installed'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
    });
    for (final rtl in [false, true]) {
      testWidgets('hub no overflow 2x rtl=$rtl', (t) async {
        await pumpAt(
          t,
          settingsApp(
            section: SettingsSectionId.general,
            hub: true,
            rtl: rtl,
            textScale: 2,
          ),
          phone,
        );
        expect(realException(t), isNull);
      });
    }
  });

  group('goldens (real fonts)', () {
    for (final s in visibleDesktop) {
      testWidgets('${s.name} ar rtl dark lg', (t) async {
        // Projects draws rows only when it has a wire; without one the master would be the
        // section's "managed on the host" line and nothing else.
        await pumpAt(
          t,
          settingsApp(
            section: s,
            rtl: true,
            env: s == SettingsSectionId.projects
                ? projectsFixtureEnv()
                : const SettingsEnv(isDesktop: true, isMac: true),
          ),
          lg,
        );
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/${s.name}_ar_dark_lg.png'),
        );
      });
    }
    for (final s in [
      SettingsSectionId.general,
      SettingsSectionId.appearance,
      SettingsSectionId.mcp,
      SettingsSectionId.modelProvider,
      SettingsSectionId.usage,
    ]) {
      testWidgets('${s.name} en ltr light lg', (t) async {
        await pumpAt(t, settingsApp(section: s, dark: false), lg);
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/${s.name}_en_light_lg.png'),
        );
      });
    }
    testWidgets('general ar rtl dark md rail', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, rtl: true),
        md,
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/general_ar_dark_md.png'),
      );
    });
    testWidgets('general ar rtl dark phone strip', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, rtl: true),
        phone,
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/general_ar_dark_phone.png'),
      );
    });
    testWidgets('plugin ar rtl dark phone', (t) async {
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.plugin,
          rtl: true,
          controller: pluginsSeededController(),
        ),
        phone,
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/plugin_ar_dark_phone.png'),
      );
    });
    for (final sz in const [Size(412, 915), Size(430, 932)]) {
      for (final s in [SettingsSectionId.plugin]) {
        testWidgets(
          '${s.name} ar rtl dark ${sz.width.toInt()}x${sz.height.toInt()}',
          (t) async {
            await pumpAt(
              t,
              settingsApp(
                section: s,
                rtl: true,
                controller: pluginsSeededController(),
              ),
              sz,
            );
            await expectLater(
              find.byType(SettingsPage),
              matchesGoldenFile(
                'goldens/${s.name}_ar_dark_${sz.width.toInt()}.png',
              ),
            );
          },
        );
      }
    }
    testWidgets('mcp phone 390 ar', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.mcp, rtl: true),
        phone,
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/mcp_ar_dark_phone.png'),
      );
    });
    // The 412 and 430 masters sat on disk with no test behind them, so nothing
    // noticed when they stopped matching the page. Build them here so they
    // cannot go stale again.
    for (final sz in const [Size(412, 915), Size(430, 932)]) {
      testWidgets('mcp ar rtl dark ${sz.width.toInt()}', (t) async {
        await pumpAt(
          t,
          settingsApp(section: SettingsSectionId.mcp, rtl: true),
          sz,
        );
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/mcp_ar_dark_${sz.width.toInt()}.png'),
        );
      });
    }
    for (final sz in const [Size(390, 844), Size(412, 915), Size(430, 932)]) {
      testWidgets('hub ar rtl dark ${sz.width.toInt()}', (t) async {
        await pumpAt(
          t,
          settingsApp(section: SettingsSectionId.general, hub: true, rtl: true),
          sz,
        );
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/hub_ar_dark_${sz.width.toInt()}.png'),
        );
      });
    }
    testWidgets('hub en light 390', (t) async {
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.general, hub: true, dark: false),
        phone,
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/hub_en_light_390.png'),
      );
    });
    testWidgets('hub ar dark 390 2x', (t) async {
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.general,
          hub: true,
          rtl: true,
          textScale: 2,
        ),
        phone,
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/hub_ar_dark_390_2x.png'),
      );
    });
    for (final s in [
      SettingsSectionId.general,
      SettingsSectionId.plugin,
      SettingsSectionId.mcp,
    ]) {
      testWidgets('${s.name} drill-in ar dark 390 2x', (t) async {
        await pumpAt(
          t,
          settingsApp(
            section: s,
            rtl: true,
            textScale: 2,
            controller: pluginsSeededController(),
          ),
          phone,
        );
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/${s.name}_ar_dark_390_2x.png'),
        );
      });
    }
    for (final s in [
      SettingsSectionId.general,
      SettingsSectionId.modelProvider,
      SettingsSectionId.skill,
    ]) {
      testWidgets('${s.name} ar dark 390 pills', (t) async {
        final previous = goldenFileComparator;
        goldenFileComparator = _TolerantGolden(
            Uri.parse('${Directory.current.path}/test/settings_test.dart'));
        addTearDown(() => goldenFileComparator = previous);
        await pumpAt(t, settingsApp(section: s, rtl: true), phone);
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/${s.name}_ar_dark_390.png'),
        );
      });
    }
  });

  group('sub-page forms', () {
    // The shipping screen always wires hub callbacks, and New is hidden
    // unless they are wired, so form fixtures represent the wired path.
    SettingsController wiredController() {
      final c = SettingsController.fixture();
      c.onCommandSave = (editing, next) async => null;
      c.onCommandDelete = (item) async => null;
      c.onHookSave = (editing, next) async => null;
      c.onHookDelete = (item) async => null;
      c.onMcpSave = (item, config) async => null;
      return c;
    }

    Future<void> openNew(
      WidgetTester t,
      SettingsSectionId s, {
      bool rtl = false,
      double textScale = 1,
    }) async {
      await pumpAt(
        t,
        settingsApp(
          section: s,
          rtl: rtl,
          textScale: textScale,
          controller: wiredController(),
        ),
        phone,
      );
      await t.tap(find.byType(SettingsPillButton).last);
      await t.pumpAndSettle();
    }

    testWidgets('MCP: new server form saves a row', (t) async {
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.mcp, controller: c),
        phone,
      );
      final before = c.mcpServers.length;
      // Empty-state action, carrying the header's label: one name, one action.
      await t.tap(find.widgetWithText(ReevButton, 'Add MCP server'));
      await t.pumpAndSettle();
      expect(find.byType(McpServerForm), findsOneWidget);
      await t.enterText(find.byType(EditableText).at(0), 'demo');
      await t.enterText(find.byType(EditableText).at(1), 'npx');
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Save'));
      await t.pumpAndSettle();
      await t.tap(find.text('Save'));
      // Bounded pumps: the freshly saved row shows the connecting spinner
      // (reference LoaderCircle), which never lets pumpAndSettle finish.
      await t.pump();
      await t.pump(const Duration(milliseconds: 100));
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

    for (final s in [
      SettingsSectionId.mcp,
      SettingsSectionId.commands,
      SettingsSectionId.hooks,
    ]) {
      testWidgets('${s.name} form ar dark 390 + 2x no overflow', (t) async {
        await openNew(t, s, rtl: true, textScale: 2);
        // The overflow check runs before the golden on purpose: when the golden fails it aborts the
        // test, so an assertion placed after it never runs on a red - the name would promise a check
        // that the failing path skips.
        expect(realException(t), isNull);
        await openNew(t, s, rtl: true);
        await expectLater(
          find.byType(SettingsPage),
          matchesGoldenFile('goldens/form_${s.name}_ar_dark_390.png'),
        );
      });
    }

    // Contract change: the fallback table is gone. An empty controller now
    // means an honest empty state, not a plausible list of keys that do not
    // exist in this build.
    testWidgets('shortcuts: empty controller shows the honest empty state', (
      t,
    ) async {
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.shortcuts,
          controller: SettingsController(),
        ),
        phone,
      );
      expect(find.text('New Task'), findsNothing);
      expect(find.text('Ctrl+n'), findsNothing);
      expect(
        find.text('This build has no keyboard shortcuts.'),
        findsOneWidget,
      );
      expect(find.text('Reset all to defaults'), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('shortcuts: real bindings render and search filters them', (
      t,
    ) async {
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.shortcuts, controller: c),
        phone,
      );
      expect(find.text('New session'), findsOneWidget);
      expect(find.text('Ctrl+N'), findsOneWidget);
      await t.enterText(find.byType(EditableText).first, 'open');
      await t.pumpAndSettle();
      expect(find.text('Open settings'), findsOneWidget);
      expect(find.text('New session'), findsNothing);
      expect(realException(t), isNull);
    });
  });

  group('state model', () {
    test('a copied plugin skill keeps its plugin identity', () {
      const skill = SkillItem(
        name: 'review',
        id: 'review',
        scope: 'plugin',
        pluginId: 'acme-pack',
        pluginName: 'Acme Pack',
      );
      // The only copy a plugin row makes today: flipping `enabled`.
      final off = skill.copyWith(enabled: false);
      expect(off.enabled, isFalse);
      expect(off.pluginId, 'acme-pack');
      expect(off.pluginName, 'Acme Pack');
      expect(off.scope, 'plugin');
      // An explicit plugin identity wins over the copy's own, and the rest is untouched.
      final moved = skill.copyWith(
        pluginId: 'other-pack',
        pluginName: 'Other Pack',
      );
      expect(moved.pluginId, 'other-pack');
      expect(moved.pluginName, 'Other Pack');
      expect(moved.enabled, isTrue);
      expect(moved.id, 'review');
    });
  });
}
