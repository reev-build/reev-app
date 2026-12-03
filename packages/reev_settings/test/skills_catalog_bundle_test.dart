import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// End-to-end catalog proof: the REAL builtin bundle
/// (backend/assets/builtin_skills/index.json, 51 entries) is turned into
/// the exact rows `host/skill-registry/listSkills` returns, then mapped
/// through skillItemsFromRegistryRows - the same function the app's
/// skills_hub.dart feeds the page - and rendered.
///
/// Row reconstruction mirrors skill_registry.rs: installed() adds
/// installPath/scope/builtin/userSettings/enabled; load_bundle() adds
/// version 1.0.0, author "Reev", skillClass (default "a"), installState
/// ("needs-install" for class-b skills with apt/pip/npm requires), and
/// enabled = defaultEnabled ?? false; list() sorts by id.
List<Map<String, dynamic>> _registryRowsFromBundle() {
  final f = File('../../backend/assets/builtin_skills/index.json');
  final idx = jsonDecode(f.readAsStringSync()) as Map<String, dynamic>;
  final skills = (idx['skills'] as List).cast<Map<String, dynamic>>();
  final rows = [
    for (final e in skills)
      () {
        final id = e['id'] as String;
        final cls = (e['skillClass'] as String?) ?? 'a';
        final req = e['requires'];
        final hasReqs = req is Map &&
            ['apt', 'pip', 'npm'].any(
              (k) => req[k] is List && (req[k] as List).isNotEmpty,
            );
        return <String, dynamic>{
          ...e,
          'name': e['name'] ?? id,
          'version': '1.0.0',
          'author': 'Reev',
          'installPath': '/bundle/$id',
          'scope': 'builtin',
          'builtin': true,
          'userSettings': const <String, dynamic>{},
          'enabled': e['defaultEnabled'] ?? false,
          'skillClass': cls,
          'installState': cls == 'b' && hasReqs ? 'needs-install' : 'ready',
        };
      }(),
  ]..sort((a, b) => (a['id'] as String).compareTo(b['id'] as String));
  return rows;
}

void main() {
  const phone = Size(390, 844);

  test('listSkills mapping of the real bundle yields the 51-skill catalog',
      () {
    final rows = _registryRowsFromBundle();
    expect(rows, hasLength(51), reason: 'bundle index.json skills array');
    final items = skillItemsFromRegistryRows(rows);
    expect(items, hasLength(51));
    expect(items.every((i) => i.scope == 'builtin' && i.builtIn), isTrue);
    // unslop-anything, agreed as part of the 51 on Dec 2, is present.
    expect(items.any((i) => i.id == 'unslop-anything'), isTrue);
    // Enabled defaults come from the bundle, not from the page.
    final enabled = items.where((i) => i.enabled).length;
    final bundleEnabled = rows.where((r) => r['enabled'] == true).length;
    expect(enabled, bundleEnabled);
  });

  testWidgets('skills page renders all 51 bundle skills', (t) async {
    final items = skillItemsFromRegistryRows(_registryRowsFromBundle());
    final c = SettingsController.fixture()..skills = items;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    expect(find.byType(SettingsResourceRow), findsNWidgets(51));
    expect(find.text('Installed'), findsOneWidget);
    expect(find.text('51 items'), findsOneWidget);
    expect(find.text('unslop-anything'), findsOneWidget);
  });

  testWidgets('golden: skills page, real 51-skill catalog (en dark)', (t) async {
    final items = skillItemsFromRegistryRows(_registryRowsFromBundle());
    final c = SettingsController.fixture()..skills = items;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      phone,
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/skills_catalog_bundle_en_dark_390.png'),
    );
  });

  testWidgets('golden: skills page, real catalog, full height (en dark)',
      (t) async {
    final items = skillItemsFromRegistryRows(_registryRowsFromBundle());
    final c = SettingsController.fixture()..skills = items;
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.skill, controller: c),
      const Size(390, 3750),
    );
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/skills_catalog_bundle_full_en_dark.png'),
    );
  });
}
