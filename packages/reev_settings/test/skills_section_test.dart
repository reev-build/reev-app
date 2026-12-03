import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Icons, MaterialApp;
import 'package:reev_design/reev_design.dart' show ReevSwitch;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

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
    expect(find.text('Workspace and personal skills'), findsOneWidget);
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
    // Only the workspace 'review' row survives; builtin and plugin groups go.
    expect(find.text('Workspace and personal skills'), findsOneWidget);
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
    await t.tap(find.text('pdf').first);
    await t.pumpAndSettle();
    expect(find.text('Slug'), findsNothing); // registry has no slug
    expect(find.text('/data/.zcode/assets/builtin_skills/pdf'), findsOneWidget);
    expect(find.text('Enabled'), findsOneWidget);
    // Detail switch toggles through the same hook.
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();
    expect(toggled, ['pdf/false']);
    expect(c.skills.first.enabled, isFalse);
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

  testWidgets('connecting and loading show a spinner, not the empty state',
      (t) async {
    for (final st in [LoadPhase.connecting, LoadPhase.loading]) {
      final c = SettingsController.fixture()
        ..skills = const []
        ..skillsLoad = LoadState(st);
      // The spinner animates forever, so pumpAt's pumpAndSettle would time
      // out: pump a fixed frame instead.
      t.view.physicalSize = phone;
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        settingsApp(section: SettingsSectionId.skill, controller: c),
      );
      await t.pump(const Duration(milliseconds: 100));
      expect(find.byKey(const ValueKey('skills-loading')), findsOneWidget);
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
    expect(find.byKey(const ValueKey('skills-loading')), findsNothing);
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
}
