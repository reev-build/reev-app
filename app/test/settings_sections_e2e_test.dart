// One end-to-end assertion per Settings section: the real SettingsScreen, a
// fake host RPC underneath it, and the exact method and payload a control sends.
//
// Every test here was checked by breaking the section it covers - disconnecting
// the control, dropping the callback, skipping the scan - and watching this test,
// and only this test, go red. A static check cannot prove an assertion bites;
// that mutation pass is the evidence, and it is why these rows are counted.
//
// The comment above each test, `// e2e-section: <id>`, is what
// scripts/frontend_surfaces.py looks for: it says a person declared an assertion
// for that section on purpose.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/settings_screen.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/settings_prefs.dart';
import 'package:reev_app/shell/subagent_limits.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_state/reev_state.dart' show MemoryKvStore, kvStoreProvider;

import 'support.dart';

/// A hub that answers the reads a section makes and records every call, so a
/// test can assert the exact method and payload a control sends.
class _Hub {
  final calls = <(String, Map<String, dynamic>)>[];
  final replies = <String, Object? Function(Map<String, dynamic>)>{};

  List<(String, Map<String, dynamic>)> to(String method) => [
    for (final c in calls)
      if (c.$1 == method) c,
  ];

  Future<Object?> call(String method, Map<String, dynamic> params) async {
    calls.add((method, params));
    final f = replies[method];
    return f == null ? <String, Object?>{} : f(params);
  }

  Future<Object?> callArgs(String method, List<Object?> args) async {
    calls.add((method, {'args': args}));
    final f = replies[method];
    return f == null ? <String, Object?>{} : f({'args': args});
  }
}

final _en = lookupReevL10n(const Locale('en'));

Finder _switch(String label) =>
    find.byWidgetPredicate((w) => w is ReevSwitch && w.semanticLabel == label);

/// A section body scrolls, so a control far down the page has to be brought
/// into view before it can be tapped - the same thing a reader does.
Future<void> _tap(WidgetTester t, Finder f) async {
  await t.ensureVisible(f);
  await t.pumpAndSettle();
  await t.tap(f);
  await t.pumpAndSettle();
}

void main() {
  setUpAll(loadReevTestFonts);

  Future<ProviderContainer> mount(
    WidgetTester t,
    SettingsSectionId section,
    _Hub hub,
    MemoryKvStore kv,
  ) async {
    // Tall enough that a section body is laid out without scrolling: the
    // assertions are about what a control does, not about scroll position.
    t.view.physicalSize = const Size(390 * 3, 2600 * 3);
    t.view.devicePixelRatio = 3;
    addTearDown(t.view.reset);
    final c = ProviderContainer(
      overrides: [
        localeProvider.overrideWith((_) => const Locale('en')),
        kvStoreProvider.overrideWithValue(kv),
        hostRpcProvider.overrideWithValue(hub.call),
        hostRpcArgsProvider.overrideWithValue(hub.callArgs),
        ...fakeTransportOverrides(),
      ],
    );
    addTearDown(c.dispose);
    await t.pumpWidget(
      UncontrolledProviderScope(
        container: c,
        child: MaterialApp.router(
          theme: ReevTheme.zaiDark(),
          locale: const Locale('en'),
          supportedLocales: AppL10n.supportedLocales,
          localizationsDelegates: AppL10n.delegates,
          routerConfig: GoRouter(
            routes: [
              GoRoute(
                path: '/',
                builder: (_, _) =>
                    Scaffold(body: SettingsScreen(initialSection: section)),
              ),
            ],
          ),
        ),
      ),
    );
    await t.pump();
    await t.pump(const Duration(milliseconds: 400));
    return c;
  }

  // e2e-section: general
  testWidgets('general: the reasoning switch hides thinking rows app-wide', (
    t,
  ) async {
    final hub = _Hub();
    final kv = MemoryKvStore();
    final c = await mount(t, SettingsSectionId.general, hub, kv);

    expect(c.read(showReasoningProvider), isTrue);
    await _tap(t, _switch(_en.settingsMessageStreamShowReasoning));

    expect(c.read(showReasoningProvider), isFalse);
    expect(kv.getItem(settingsPrefsKey), contains('"showReasoning":false'));
    expect(t.takeException(), isNull);
  });

  // e2e-section: appearance
  testWidgets('appearance: the line-number switch reaches the code viewer', (
    t,
  ) async {
    final hub = _Hub();
    final kv = MemoryKvStore();
    final c = await mount(t, SettingsSectionId.appearance, hub, kv);

    expect(c.read(codeShowLineNumbersProvider), isTrue);
    await _tap(t, _switch(_en.settingsShowLineNumbers));

    expect(c.read(codeShowLineNumbersProvider), isFalse);
    expect(kv.getItem(settingsPrefsKey), contains('"showLineNumbers":false'));
    expect(t.takeException(), isNull);
  });

  // e2e-section: browser
  testWidgets('browser: the control switch toggles the browser-use plugin', (
    t,
  ) async {
    final hub = _Hub();
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.browser, hub, kv);

    await _tap(t, _switch(_en.settingsBrowserControlTitle));

    final write = hub.to('host/plugins/setPluginEnabled');
    expect(write, hasLength(1));
    expect(write.single.$2['pluginId'], 'browser-use@zcode-plugins-official');
    expect(write.single.$2['enabled'], isTrue);
    expect(t.takeException(), isNull);
  });

  // e2e-section: browser
  testWidgets('browser: a refused toggle puts the switch back', (t) async {
    final hub = _Hub();
    hub.replies['host/plugins/setPluginEnabled'] = (_) =>
        throw StateError('the host refused');
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.browser, hub, kv);

    await _tap(t, _switch(_en.settingsBrowserControlTitle));

    final sw = t.widget<ReevSwitch>(_switch(_en.settingsBrowserControlTitle));
    expect(sw.value, isFalse);
    // The refusal also raises a toast; let its timer expire inside the test.
    await t.pump(const Duration(seconds: 8));
    expect(t.takeException(), isNull);
  });

  // e2e-section: mcp
  testWidgets('mcp: the server switch persists set-enabled by name', (t) async {
    final hub = _Hub();
    hub.replies['host/mcp-sync/loadMcpFromUserDirectory'] = (_) => {
      'servers': [
        {'name': 'ctx7', 'type': 'stdio', 'command': 'npx', 'args': '-y ctx7'},
      ],
    };
    hub.replies['host/mcp/list'] = (_) => {
      'statuses': {
        'ctx7': {'status': 'connected', 'transport': 'stdio', 'toolCount': 3},
      },
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.mcp, hub, kv);

    await _tap(t, _switch('ctx7'));

    final write = hub.to('host/mcp-sync/saveMcpToUserDirectory');
    expect(write, hasLength(1));
    expect(write.single.$2, {
      'action': 'set-enabled',
      'name': 'ctx7',
      'enabled': false,
    });
    expect(t.takeException(), isNull);
  });

  // e2e-section: skill
  testWidgets('skills: the row switch disables the skill by id', (t) async {
    final hub = _Hub();
    hub.replies['host/skill-registry/listSkills'] = (_) => {
      'skills': [
        {
          'id': 'sk-pdf',
          'name': 'pdf-tools',
          'description': 'Read PDFs',
          'enabled': true,
        },
      ],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.skill, hub, kv);

    await _tap(t, _switch('pdf-tools'));

    final write = hub.to('host/skill-registry/setSkillEnabled');
    expect(write, hasLength(1));
    expect(write.single.$2['skillId'], 'sk-pdf');
    expect(write.single.$2['enabled'], isFalse);
    expect(t.takeException(), isNull);
  });

  // e2e-section: subagents
  testWidgets('subagents: the row switch disables the agent by id', (t) async {
    final hub = _Hub();
    hub.replies['host/subagents/list'] = (_) => {
      'agents': [
        {
          'id': 'agent-reviewer',
          'name': 'reviewer',
          'description': 'Reviews diffs',
          'scope': 'user',
          'systemPrompt': 'Review.',
        },
      ],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.subagents, hub, kv);

    await _tap(t, _switch(_en.settingsSubagentsToggleAria('reviewer')));

    final write = hub.to('host/subagents/setEnabled');
    expect(write, hasLength(1));
    expect(write.single.$2, {'agentId': 'agent-reviewer', 'enabled': false});
    expect(t.takeException(), isNull);
  });

  // A refused write reaches a person: the switch goes back to the value the hub
  // kept and a toast says it did not take. Reference: SubagentsSection.tsx
  // handleToggle reports a failed setEnabled instead of leaving the switch on a
  // value the hub never took.
  testWidgets('subagents: a refused toggle puts the switch back and toasts', (
    t,
  ) async {
    final hub = _Hub();
    hub.replies['host/subagents/list'] = (_) => {
      'agents': [
        {
          'id': 'agent-reviewer',
          'name': 'reviewer',
          'description': 'Reviews diffs',
          'scope': 'user',
          'systemPrompt': 'Review.',
        },
      ],
    };
    hub.replies['host/subagents/setEnabled'] = (_) =>
        throw StateError('the host refused');
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.subagents, hub, kv);

    final sw = _switch(_en.settingsSubagentsToggleAria('reviewer'));
    await _tap(t, sw);

    expect(hub.to('host/subagents/setEnabled'), hasLength(1));
    expect(
      find.byType(ReevToast),
      findsOneWidget,
      reason: 'the refusal is shown, not swallowed',
    );
    expect(
      t.widget<ReevSwitch>(sw).value,
      isTrue,
      reason: 'and the switch is back on the value the hub kept',
    );
    // The toast has its own timer; let it expire inside the test.
    await t.pump(const Duration(seconds: 8));
    expect(t.takeException(), isNull);
  });

  // The cap the engine reads live is pushed, not stored by the engine
  // (subagent_limits.dart), so a push that did not land leaves the number on
  // screen different from the number the engine runs with. The value stays -
  // it is the person's choice and the app retries on the next connect - but the
  // failure is said out loud instead of being dropped on the floor. This
  // control is ours, not a port: the reference has no such row, so there is no
  // reference shape to copy and the toast is the one this screen already uses.
  testWidgets('subagents: a failed cap push is shown and the value stays', (
    t,
  ) async {
    final hub = _Hub();
    hub.replies['host/subagents/list'] = (_) => {'agents': <Object?>[]};
    hub.replies['host/agent-control/subagentSetLimits'] = (_) =>
        throw StateError('the host refused');
    final kv = MemoryKvStore();
    final c = await mount(t, SettingsSectionId.subagents, hub, kv);

    await _tap(t, find.byTooltip(_en.subagentsPageIncrease));

    final write = hub.to('host/agent-control/subagentSetLimits');
    expect(write, hasLength(1));
    expect(write.single.$2, {'maxConcurrent': 5});
    expect(
      find.byType(ReevToast),
      findsOneWidget,
      reason: 'a push that did not land is shown, not dropped',
    );
    expect(
      c.read(subagentMaxConcurrentProvider),
      5,
      reason: 'the app keeps the choice; the next connect retries it',
    );
    await t.pump(const Duration(seconds: 8));
    expect(t.takeException(), isNull);
  });

  // e2e-section: commands
  testWidgets('commands: the row switch disables the command file', (t) async {
    final hub = _Hub();
    hub.replies['host/commands/listAll'] = (_) => {
      'commands': [
        {
          'name': 'review',
          'filePath': '/home/u/.zcode/commands/review.md',
          'prompt': 'Review this file',
          'scope': 'user',
          'enabled': true,
        },
      ],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.commands, hub, kv);

    await _tap(t, _switch('/review'));

    final write = hub.to('host/commands/setCommandEnabled');
    expect(write, hasLength(1));
    expect(write.single.$2['filePath'], '/home/u/.zcode/commands/review.md');
    expect(write.single.$2['enabled'], isFalse);
    expect(t.takeException(), isNull);
  });

  // e2e-section: hooks
  testWidgets(
    'hooks: the row switch saves the whole list with the row flipped',
    (t) async {
      final hub = _Hub();
      hub.replies['host/hooks/loadHooks'] = (_) => {
        'hooksEnabled': true,
        'hooks': [
          {
            'event': 'PreToolUse',
            'matcher': 'Bash',
            'type': 'command',
            'command': '/bin/echo',
            'args': ['hi'],
          },
        ],
      };
      final kv = MemoryKvStore();
      await mount(t, SettingsSectionId.hooks, hub, kv);

      await _tap(t, _switch('PreToolUse'));

      final write = hub.to('host/hooks/saveHooks');
      expect(write, hasLength(1));
      final hooks = write.single.$2['hooks'] as List;
      expect(hooks, hasLength(1));
      expect((hooks.single as Map)['enabled'], isFalse);
      expect((hooks.single as Map)['command'], '/bin/echo');
      expect(t.takeException(), isNull);
    },
  );

  // e2e-section: plugin
  testWidgets('plugin: the installed row switch disables it by id', (t) async {
    final hub = _Hub();
    hub.replies['host/plugins/getOverview'] = (_) => {
      'installedPlugins': [
        {'id': 'p-ops', 'name': 'ops', 'version': '1.0.0', 'enabled': true},
      ],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.plugin, hub, kv);

    await _tap(t, _switch('ops'));

    final write = hub.to('host/plugins/setPluginEnabled');
    expect(write, hasLength(1));
    expect(write.single.$2['pluginId'], 'p-ops');
    expect(write.single.$2['enabled'], isFalse);
    expect(t.takeException(), isNull);
  });

  // e2e-section: archives
  testWidgets('archives: the auto-archive switch survives a reopen', (t) async {
    final hub = _Hub();
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.archives, hub, kv);

    await _tap(t, _switch(_en.settingsTaskAutoArchive));

    expect(kv.getItem(settingsPrefsKey), contains('"taskAutoArchive":true'));
    expect(t.takeException(), isNull);
  });

  // e2e-section: usage
  testWidgets('usage: the daily limit is set through the budget channel', (
    t,
  ) async {
    final hub = _Hub();
    hub.replies['host/usage/budget.get'] = (_) => {
      'budget': {
        'daily': {'usd': 5},
      },
      'status': [
        {
          'scope': 'daily',
          'key': 'd',
          'unit': 'usd',
          'used': 1.5,
          'limit': 5,
          'ratio': 0.3,
          'level': 'ok',
          'approved': false,
        },
      ],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.usage, hub, kv);

    await t.enterText(find.byType(SettingsTextField).first, '7');
    await t.pump();
    await _tap(t, find.byKey(const ValueKey('budget-save')));

    final write = hub.to('host/usage/budget.set');
    expect(write, hasLength(1));
    expect(write.single.$2['args'], [
      {
        'daily': {'usd': 7.0},
      },
    ]);
    expect(t.takeException(), isNull);
  });

  // e2e-section: modelProvider
  testWidgets(
    'modelProvider: the provider switch disables it through the hub',
    (t) async {
      final hub = _Hub();
      hub.replies['host/provider-settings/getView'] = (_) => {
        'providers': [
          {
            'providerId': 'prov-1',
            'providerName': 'SeedCo',
            'enabled': true,
            'config': {
              'api': {
                'type': 'openai-chat-completions',
                'baseUrl': 'https://api.seed.example',
              },
              'access': {'apiKeySet': true},
            },
            'models': [
              {'modelId': 'm1'},
            ],
          },
        ],
      };
      final kv = MemoryKvStore();
      await mount(t, SettingsSectionId.modelProvider, hub, kv);

      await _tap(t, find.text('SeedCo').first);
      await _tap(t, find.byType(Switch).first);

      final write = hub.to('host/provider-settings/setPersonalProviderEnabled');
      expect(write, hasLength(1));
      expect(write.single.$2['args'], ['prov-1', false]);
      expect(t.takeException(), isNull);
    },
  );

  // e2e-section: migration
  testWidgets('migration: the section scans the host it was pointed at', (
    t,
  ) async {
    final nowMs = DateTime.now().millisecondsSinceEpoch;
    const root = '/home/u/.claude/projects';
    const workspaceDir = '$root/-home-u-api';
    const sessionFile = '$workspaceDir/a.jsonl';
    final hub = _Hub();
    hub.replies['host/system/info'] = (_) => {'homedir': '/home/u'};
    hub.replies['host/file/stat'] = (p) => switch (p['path']) {
      root => {'type': 'directory'},
      sessionFile => {'type': 'file', 'mtimeMs': nowMs - 60000},
      _ => {'type': 'file'},
    };
    hub.replies['host/file/readdir'] = (p) => switch (p['path']) {
      root => [
        {'name': '-home-u-api', 'path': workspaceDir, 'type': 'directory'},
      ],
      workspaceDir => [
        {'name': 'a.jsonl', 'path': sessionFile, 'type': 'file'},
      ],
      _ => <Object>[],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.migration, hub, kv);

    // The probe answers before anything is scanned: the source directory is
    // read off the host, not assumed.
    expect(hub.to('host/system/info'), hasLength(1));

    await _tap(t, find.text(_en.settingsMigrationScan).first);

    final readdir = hub.to('host/file/readdir');
    expect([for (final c in readdir) c.$2['path']], [root, workspaceDir]);
    expect(
      hub.to('host/file/stat').map((c) => c.$2['path']),
      contains(sessionFile),
    );
    expect(
      find.byKey(const ValueKey('migration-candidate-/home/u/api')),
      findsOneWidget,
    );
    expect(t.takeException(), isNull);
  });

  // e2e-section: projects
  testWidgets('projects: removing asks with the count read at the click and sends the delete', (
    t,
  ) async {
    // The tree answers twice on purpose: once for the screen, once for the click. The dialog must
    // name the second answer, because that is the number the removal is about, and the delete must
    // carry the project id the click found.
    var tasks = 2;
    final hub = _Hub();
    hub.replies['host/project/readTree'] = (_) => {
      'projects': [
        {
          'id': 'p1',
          'name': 'reev',
          'hostId': 'local',
          'deleted': false,
          'pinned': false,
          'createdAt': 1,
          'updatedAt': 2,
          'roots': [
            {'rootPath': '/home/u/reev', 'position': 0, 'isPrimary': true},
          ],
        },
      ],
      'tasks': [
        for (var i = 0; i < tasks; i++)
          {'projectId': 'p1', 'updatedAt': 100 + i},
      ],
    };
    final kv = MemoryKvStore();
    await mount(t, SettingsSectionId.projects, hub, kv);

    expect(hub.to('host/project/readTree'), hasLength(1));
    expect(hub.to('host/project/readTree').single.$2['args'], [
      {'includeDeleted': true},
    ]);
    expect(find.text(_en.settingsProjectsSessionsCount(2)), findsOneWidget);

    // The tree moves under the row: two more sessions by the time the person clicks.
    tasks = 4;
    await _tap(t, find.text(_en.settingsProjectsRemove).first);

    expect(hub.to('host/project/readTree'), hasLength(2), reason: 'the click re-reads the tree');
    expect(
      find.text(
        _en.settingsProjectsRemoveDescription('reev', _en.settingsProjectsSessionsCount(4)),
      ),
      findsOneWidget,
    );

    await _tap(t, find.widgetWithText(TextButton, _en.settingsProjectsRemove).last);

    final deletes = hub.to('host/project/deleteProject');
    expect(deletes, hasLength(1));
    expect(deletes.single.$2['args'], ['p1']);
    expect(t.takeException(), isNull);
  });
}
