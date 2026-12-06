import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Icons, MaterialApp, Dialog;
import 'package:reev_design/reev_design.dart' show ReevSwitch;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_settings/src/sections/skills_section.dart'
    show skillsRemoteSyncHiddenReason;

import 'harness.dart';

/// Fixture rows mirror the real builtin bundle entries (id, author, path
/// shape); names are the agreed 51-skill catalog.
List<SkillItem> _catalog() => const [
  SkillItem(
    id: 'pdf',
    name: 'pdf',
    description: 'Read, split and merge PDF files.',
    scope: 'builtin',
    enabled: true,
    version: '1.0.0',
    author: 'Reev',
    installPath: '/data/.zcode/assets/builtin_skills/pdf',
    skillClass: 'a',
    builtIn: true,
  ),
  SkillItem(
    id: 'unslop-anything',
    name: 'unslop-anything',
    description: 'Remove AI-slop patterns from generated writing.',
    scope: 'builtin',
    enabled: false,
    version: '1.0.0',
    author: 'Reev',
    installPath: '/data/.zcode/assets/builtin_skills/unslop-anything',
    builtIn: true,
  ),
  SkillItem(
    id: 'review',
    name: 'review',
    description: 'Review the current diff for bugs.',
    scope: 'workspace',
  ),
  SkillItem(name: 'computer-use', scope: 'plugin'),
];

void main() {
  const phone = Size(390, 844);

  testWidgets('skills page renders the live catalog grouped by scope',
      (t) async {
    final c = SettingsController.fixture()..skills = _catalog();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.text('pdf'), findsWidgets);
    expect(find.text('unslop-anything'), findsOneWidget);
    expect(find.text('review'), findsOneWidget);
    expect(find.text('computer-use'), findsOneWidget);
    // Reference: ONE "Installed" group holds builtin + workspace skills
    // (3 here); plugin skills get their own group.
    expect(find.text('Installed'), findsOneWidget);
    expect(find.text('3 items'), findsOneWidget);
    expect(find.text('Workspace and personal skills'), findsNothing);
    expect(find.text('Plugin skills'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('search filters the grouped lists and shows the search empty state',
      (t) async {
    final c = SettingsController.fixture()..skills = _catalog();
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    await t.enterText(
      find.descendant(
        of: find.byType(SettingsSearchField),
        matching: find.byType(EditableText),
      ),
      'review',
    );
    await t.pumpAndSettle();
    // Only the 'review' row survives; the plugin group goes.
    expect(find.text('Installed'), findsOneWidget);
    expect(find.text('1 item'), findsOneWidget);
    expect(find.text('Plugin skills'), findsNothing);
    expect(find.text('pdf'), findsNothing);
    expect(find.text('unslop-anything'), findsNothing);
    expect(find.text('computer-use'), findsNothing);
    await t.enterText(
      find.descendant(
        of: find.byType(SettingsSearchField),
        matching: find.byType(EditableText),
      ),
      'zzz',
    );
    await t.pumpAndSettle();
    expect(find.text('No skills match your search'), findsOneWidget);
  });

  testWidgets('toggle reaches onSkillToggle; row tap opens the detail view',
      (t) async {
    final toggled = <String>[];
    final c = SettingsController.fixture()
      ..skills = _catalog()
      ..onSkillToggle = (item, v) => toggled.add('${item.id}/$v');
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    // Row switch toggles through the hook.
    await t.tap(find.byType(ReevSwitch).first);
    await t.pumpAndSettle();
    expect(toggled, ['pdf/false']);
    expect(c.skills.first.enabled, isFalse);
    // Row tap opens the detail DIALOG (reference): fields, no switch/delete.
    await t.tap(find.text('pdf').first);
    await t.pumpAndSettle();
    expect(find.byType(Dialog), findsOneWidget);
    expect(find.text('Slug'), findsNothing); // registry has no slug
    expect(find.text('/data/.zcode/assets/builtin_skills/pdf'), findsOneWidget);
    expect(find.text('Disabled'), findsOneWidget);
    expect(
      find.descendant(of: find.byType(Dialog), matching: find.byType(ReevSwitch)),
      findsNothing,
    );
    await t.tap(find.byIcon(Icons.close));
    await t.pumpAndSettle();
    expect(find.byType(Dialog), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('plugin-scope rows have no enable switch (builtin rows do)',
      (t) async {
    final c = SettingsController.fixture()
      ..skills = const [SkillItem(name: 'computer-use', scope: 'plugin')];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.byType(ReevSwitch), findsNothing);
    await t.tap(find.text('computer-use'));
    await t.pumpAndSettle();
    expect(find.byType(ReevSwitch), findsNothing); // detail view too
    c.skills = _catalog();
  });

  testWidgets('connecting and loading show a loading line, not the empty state',
      (t) async {
    for (final st in [LoadPhase.connecting, LoadPhase.loading]) {
      final c = SettingsController.fixture()
        ..skills = const []
        ..skillsLoad = LoadState(st);
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.skill, controller: c),
        phone,
      );
      expect(find.text('Loading...'), findsOneWidget);
      expect(find.text('No skills installed'), findsNothing);
    }
  });

  testWidgets('error shows the message and Retry calls skillsLoad.retry',
      (t) async {
    var retried = 0;
    final c = SettingsController.fixture()
      ..skills = const []
      ..skillsLoad = LoadState(
        LoadPhase.error,
        error: 'unknown channel host/skill-registry',
        retry: () async => retried++,
      );
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.text('unknown channel host/skill-registry'), findsOneWidget);
    expect(find.text('No skills installed'), findsNothing);
    await t.tap(find.text('Retry'));
    await t.pumpAndSettle();
    expect(retried, 1);
  });

  testWidgets('error with stale rows keeps the rows and shows a banner',
      (t) async {
    final c = SettingsController.fixture()
      ..skills = _catalog()
      ..skillsLoad = const LoadState(LoadPhase.error, error: 'rpc failed');
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.text('rpc failed'), findsOneWidget);
    expect(find.text('review'), findsOneWidget);
    expect(find.text('Retry'), findsOneWidget);
  });

  testWidgets('Installed header carries the actions; empty state has New/Import',
      (t) async {
    var created = 0;
    final c = SettingsController.fixture()
      ..skills = const []
      ..skillsLoad = const LoadState(LoadPhase.ready)
      ..onSkillCreate = () { created++; }
      ..onSkillsRefresh = () async {};
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.text('Refresh'), findsOneWidget);
    expect(find.text('No skills installed'), findsOneWidget);
    // header "New skill" + empty-state "New skill"
    expect(find.text('New skill'), findsNWidgets(2));
    await t.tap(find.text('New skill').last);
    expect(created, 1);
  });

  testWidgets('plugin skills group by pluginId, labelled by pluginName',
      (t) async {
    final c = SettingsController.fixture()
      ..skills = const [
        SkillItem(name: 'a1', scope: 'plugin', pluginId: 'foo@m1', pluginName: 'foo'),
        SkillItem(name: 'a2', scope: 'plugin', pluginId: 'foo@m1', pluginName: 'foo'),
        SkillItem(name: 'b1', scope: 'plugin', pluginId: 'foo@m2', pluginName: 'foo'),
        SkillItem(name: 'x1', scope: 'plugin'),
      ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    // Same name in two marketplaces is two groups; a row with no plugin
    // identity keeps the flat fallback group.
    expect(find.text('foo'), findsNWidgets(2));
    expect(find.text('Plugin skills'), findsOneWidget);
    expect(find.text('a1'), findsOneWidget);
    expect(find.text('x1'), findsOneWidget);
  });

  testWidgets('detail Scope field names the plugin, never its id', (t) async {
    final c = SettingsController.fixture()
      ..skills = const [
        SkillItem(
          name: 'a1',
          scope: 'plugin',
          pluginId: 'zcode-guide@zcode-plugins-official',
          pluginName: 'Zcode Guide',
        ),
        SkillItem(
          name: 'x1',
          scope: 'plugin',
          pluginId: 'anon@mkt',
        ),
      ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    // A named plugin row: the Scope field carries the plugin's name.
    await t.tap(find.text('a1'));
    await t.pumpAndSettle();
    expect(
      find.descendant(
        of: find.byType(Dialog),
        matching: find.text('Zcode Guide'),
      ),
      findsOneWidget,
    );
    expect(find.textContaining('zcode-guide@'), findsNothing);
    await t.tap(find.byIcon(Icons.close));
    await t.pumpAndSettle();
    // A plugin row the registry gave no name: the localised label, still not
    // the id. The prefix match in _scopeLabel is what keeps this branch
    // reachable at all.
    await t.tap(find.text('x1'));
    await t.pumpAndSettle();
    expect(
      find.descendant(of: find.byType(Dialog), matching: find.text('Plugin')),
      findsOneWidget,
    );
    expect(find.textContaining('anon@'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('search hides Installed when only plugin skills match',
      (t) async {
    final c = SettingsController.fixture()
      ..skills = const [
        SkillItem(name: 'review', scope: 'workspace'),
        SkillItem(
          name: 'deploy-helper',
          scope: 'plugin',
          pluginId: 'ops@m1',
          pluginName: 'ops',
        ),
      ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    await t.enterText(
      find.descendant(
        of: find.byType(SettingsSearchField),
        matching: find.byType(EditableText),
      ),
      'deploy',
    );
    await t.pumpAndSettle();
    expect(find.text('Installed'), findsNothing);
    expect(find.text('ops'), findsWidgets);
    expect(find.text('deploy-helper'), findsOneWidget);
  });

  testWidgets('ready and empty is the only state that says no skills',
      (t) async {
    final c = SettingsController.fixture()
      ..skills = const []
      ..skillsLoad = const LoadState(LoadPhase.ready);
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.text('Loading...'), findsNothing);
    expect(find.text('Retry'), findsNothing);
  });

  testWidgets('delete asks for confirmation and calls onSkillDelete',
      (t) async {
    String? deleted;
    final c = SettingsController.fixture()
      ..skills = _catalog()
      ..onSkillDelete = (item) async {
        deleted = item.id;
        return null;
      };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    // Builtin rows have no delete action; the workspace one does.
    expect(find.byIcon(Icons.delete_outline), findsOneWidget);
    await t.tap(find.byIcon(Icons.delete_outline));
    await t.pumpAndSettle();
    await t.tap(find.text('Delete').last);
    await t.pumpAndSettle();
    expect(deleted, 'review');
    expect(realException(t), isNull);
  });

  testWidgets('skills page: catalog (en dark)', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.skill,
        controller: SettingsController.fixture()..skills = _catalog(),
      ),
      phone,
    );
    await expectLater(
      find.byType(SettingsPage),
      matchesGoldenFile('goldens/skills_catalog_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('skills page: catalog (ar dark)', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.skill,
        rtl: true,
        controller: SettingsController.fixture()..skills = _catalog(),
      ),
      phone,
    );
    await expectLater(
      find.byType(SettingsPage),
      matchesGoldenFile('goldens/skills_catalog_ar_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('skills page: detail view', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.skill,
        controller: SettingsController.fixture()..skills = _catalog(),
      ),
      phone,
    );
    await t.tap(find.text('pdf').first);
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/skills_detail_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('skills page: honest empty state without hub data', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.skill,
        // Registry answered with nothing: the only state that may say so.
        controller: SettingsController.fixture()
          ..skillsLoad = const LoadState(LoadPhase.ready),
      ),
      phone,
    );
    expect(find.text('No skills installed'), findsOneWidget);
    await expectLater(
      find.byType(SettingsPage),
      matchesGoldenFile('goldens/skills_empty_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  _remoteSyncGateTests();
}

/// The remote-sync button is the remote workspace feature's skill sync, so it must be absent for
/// every condition the reference checks and present only for an ssh or wsl session. Both branches
/// are asserted, so the day a remote target exists the button is proven to appear rather than hoped to.
void _remoteSyncGateTests() {
  const phone = Size(390, 844);
  group('skills remote sync gate', () {
    test('hidden reasons are the reference four conditions, and null only for ssh or wsl', () {
      expect(
        skillsRemoteSyncHiddenReason(
          clientMode: 'web-remote-replayable',
          remoteSessionId: 's1',
          remoteTargetKind: 'ssh',
        ),
        isNotNull,
      );
      expect(
        skillsRemoteSyncHiddenReason(
          hasLocalSourceService: false,
          remoteSessionId: 's1',
          remoteTargetKind: 'ssh',
        ),
        isNotNull,
      );
      expect(
        skillsRemoteSyncHiddenReason(remoteTargetKind: 'ssh'),
        'no remote session',
      );
      expect(
        skillsRemoteSyncHiddenReason(remoteSessionId: 's1', remoteTargetKind: 'local'),
        'the session target is not ssh or wsl',
      );
      expect(
        skillsRemoteSyncHiddenReason(remoteSessionId: 's1', remoteTargetKind: 'ssh'),
        isNull,
      );
      expect(
        skillsRemoteSyncHiddenReason(remoteSessionId: 's1', remoteTargetKind: 'wsl'),
        isNull,
      );
    });

    testWidgets('the button is absent on a phone-only client', (t) async {
      final c = SettingsController.fixture()
        ..skills = _catalog()
        ..onSkillsRemoteSync = () {};
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.skill, controller: c),
        phone,
      );
      expect(find.byIcon(Icons.sync), findsNothing);
    });

    testWidgets('the button appears for a session on an ssh target', (t) async {
      var tapped = 0;
      final c = SettingsController.fixture()
        ..skills = _catalog()
        ..skillsRemoteSessionId = 's1'
        ..skillsRemoteTargetKind = 'ssh'
        ..onSkillsRemoteSync = () => tapped++;
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.skill, controller: c),
        phone,
      );
      final sync = find.byIcon(Icons.sync);
      expect(sync, findsOneWidget);
      await t.tap(sync);
      await t.pumpAndSettle();
      expect(tapped, 1);
    });
  });
}
