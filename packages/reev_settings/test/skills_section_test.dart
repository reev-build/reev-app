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
    expect(find.text('Slug'), findsOneWidget);
    expect(find.text('/data/.zcode/assets/builtin_skills/pdf'), findsOneWidget);
    expect(find.text('Enabled'), findsOneWidget);
    // Detail switch toggles through the same hook.
    await t.tap(find.byType(ReevSwitch));
    await t.pumpAndSettle();
    expect(toggled, ['pdf/false']);
    expect(c.skills.first.enabled, isFalse);
    expect(realException(t), isNull);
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
        controller: SettingsController.fixture(),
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
