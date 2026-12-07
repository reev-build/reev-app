import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/screens/active_composer_base.dart'
    show activeComposerBaseProvider;
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/skills_hub.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart';
import 'support/strict_host.dart';

void main() {
  test('skillsListProvider maps host/skill-registry/listSkills rows',
      () async {
    final c = ProviderContainer(overrides: [
      activeComposerBaseProvider.overrideWith((ref) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('ns', 'host', null),
          )),
      ...strictHostOverrides((method, params) async {
        expect(method, 'host/skill-registry/listSkills');
        expect(params['workspacePath'], '/w');
        return {
          'skills': [
            {'id': 'pdf', 'name': 'pdf', 'description': 'PDFs',
             'scope': 'builtin', 'builtin': true, 'enabled': true,
             'version': '1.0.0', 'author': 'Reev',
             'installPath': '/bundle/pdf', 'installState': 'ready',
             'skillClass': 'a'},
            {'id': 'review', 'name': 'review', 'scope': 'workspace',
             'enabled': false},
            {'id': 'cu', 'name': 'computer-use', 'scope': 'plugin'},
          ],
        };
      }),
    ]);
    addTearDown(c.dispose);
    final items = await c.read(skillsListProvider.future);
    expect(items, hasLength(3));
    expect(items![0].id, 'pdf');
    expect(items[0].scope, 'builtin');
    expect(items[0].builtIn, isTrue);
    expect(items[0].version, '1.0.0');
    expect(items[0].installPath, '/bundle/pdf');
    expect(items[1].enabled, isFalse);
    expect(items[1].scope, 'workspace');
    expect(items[2].scope, 'plugin');
    expect(items[2].enabled, isTrue); // absent != false
  });

  test('skillsListProvider still lists when no workspace is active',
      () async {
    final c = ProviderContainer(overrides: [
      activeComposerBaseProvider.overrideWith((ref) => null),
      ...strictHostOverrides((method, params) async {
        expect(method, 'host/skill-registry/listSkills');
        expect(params.containsKey('workspacePath'), isFalse);
        return {
          'skills': [
            {'id': 'pdf', 'name': 'pdf', 'scope': 'builtin', 'builtin': true},
          ],
        };
      }),
    ]);
    addTearDown(c.dispose);
    final items = await c.read(skillsListProvider.future);
    expect(items, hasLength(1));
    expect(items!.single.scope, 'builtin');
  });

  test('refreshSkills hits host/skill-registry/refresh', () async {
    String? called;
    Map? sent;
    final ok = await refreshSkills((method, params) async {
      called = method;
      sent = params;
      return {};
    }, null);
    expect(ok, isTrue);
    expect(called, 'host/skill-registry/refresh');
    expect(sent!.containsKey('workspacePath'), isFalse);
  });

  test('uninstallSkill posts the skill id', () async {
    Map? sent;
    final ok = await uninstallSkill((method, params) async {
      expect(method, 'host/skill-registry/uninstallSkill');
      sent = params;
      return {};
    }, '/w', const SkillItem(id: 'review', name: 'review'));
    expect(ok, isTrue);
    expect(sent!['skillId'], 'review');
    expect(sent!['workspacePath'], '/w');
  });

  test('skillsListProvider is null without a hub', () async {
    final c = ProviderContainer(overrides: [
      // A non-WS transport: hostRpcProvider yields null, so no hub calls.
      hostRpcProvider.overrideWithValue(null),
    ]);
    addTearDown(c.dispose);
    final items = await c.read(skillsListProvider.future);
    expect(items, isNull);
  });

  test('an rpc failure surfaces as a provider error, not null or empty',
      () async {
    final c = ProviderContainer(overrides: [
      activeComposerBaseProvider.overrideWith((ref) => null),
      ...strictHostOverrides((m, p) async => throw Exception('boom')),
    ]);
    addTearDown(c.dispose);
    await expectLater(c.read(skillsListProvider.future), throwsException);
    expect(c.read(skillsListProvider).hasError, isTrue);
  });
}
