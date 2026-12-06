import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart' show ReevButton, ReevSwitch;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// Wiring proofs for the Commands / Hooks / Memory / Browser / ComputerUse
/// sections: every interactive control reaches its hub callback, saves keep
/// the fields the UI does not show, and controls without a hub channel are
/// hidden rather than dead.
void main() {
  const phone = Size(390, 844);

  group('CommandsSection', () {
    CommandItem reviewCommand() => CommandItem(
          name: 'review',
          description: 'Review code',
          argumentHint: '[file]',
          prompt: 'Review this file',
          filePath: '/home/u/.zcode/commands/review.md',
        );

    SettingsController commandsController(List<CommandItem> items) =>
        SettingsController.fixture()
          ..commands = items
          ..commandsLoad = const LoadState(LoadPhase.ready);

    testWidgets('plugin badge shows the name, never the scope string',
        (t) async {
      final c = commandsController([
        const CommandItem(name: 'deploy', scope: 'plugin', pluginName: 'Ops'),
        // The shape the guard exists for: a row that carries the plugin
        // identity in its scope, as skills rows do.
        const CommandItem(name: 'ship', scope: 'plugin:ops@mkt'),
      ]);
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      expect(find.text('Ops'), findsOneWidget);
      expect(find.text('Plugin'), findsOneWidget);
      expect(find.text('plugin:ops@mkt'), findsNothing);
      expect(find.textContaining('ops@mkt'), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('shows loading while the hub has not answered', (t) async {
      final c = SettingsController.fixture()
        ..commandsLoad = const LoadState(LoadPhase.connecting);
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      expect(find.text('Loading...'), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('load error renders the message and retry calls the hook',
        (t) async {
      var retried = 0;
      final c = SettingsController.fixture()
        ..commandsLoad = LoadState(
          LoadPhase.error,
          error: 'fault.service.unavailable',
          retry: () async => retried++,
        );
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      expect(find.text('fault.service.unavailable'), findsOneWidget);
      await t.tap(find.text('Retry'));
      await t.pumpAndSettle();
      expect(retried, 1);
      expect(realException(t), isNull);
    });

    testWidgets('edit save keeps prompt and argumentHint', (t) async {
      CommandItem? saved;
      final c = commandsController([reviewCommand()])
        ..onCommandSave = (editing, next) async {
          saved = next;
          return null;
        };
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      await t.tap(find.text('/review [file]'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Save'));
      await t.pumpAndSettle();
      await t.tap(find.text('Save'));
      await t.pumpAndSettle();
      expect(saved, isNotNull);
      expect(saved!.name, 'review');
      expect(saved!.prompt, 'Review this file');
      expect(saved!.argumentHint, '[file]');
      expect(saved!.filePath, '/home/u/.zcode/commands/review.md');
      // Back on the list after a successful save.
      expect(find.text('/review [file]'), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('enable switch calls the hub toggle', (t) async {
      bool? got;
      final c = commandsController([reviewCommand()])
        ..onCommandToggle = (item, v) => got = v;
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      await t.tap(find.byType(ReevSwitch));
      await t.pumpAndSettle();
      expect(got, isFalse);
      expect(c.commands.single.enabled, isFalse);
      expect(realException(t), isNull);
    });

    testWidgets('delete runs the confirm dialog and the hub delete',
        (t) async {
      CommandItem? deleted;
      final c = commandsController([reviewCommand()])
        ..onCommandSave = (editing, next) async {
          return null;
        }
        ..onCommandDelete = (item) async {
          deleted = item;
          return null;
        };
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      await t.tap(find.text('/review [file]'));
      await t.pumpAndSettle();
      await t.tap(find.text('Delete'));
      await t.pumpAndSettle();
      // Confirm dialog (settingsCommandsDeleteDescription).
      await t.ensureVisible(find.text('Delete').last);
      await t.pumpAndSettle();
      await t.tap(find.text('Delete').last);
      await t.pumpAndSettle();
      expect(deleted, isNotNull);
      expect(deleted!.name, 'review');
      expect(realException(t), isNull);
    });

    testWidgets('no hub callbacks: read-only, no New action', (t) async {
      final c = commandsController([reviewCommand()]);
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.commands, controller: c),
        phone,
      );
      // Row renders; without onCommandSave the form cannot open and without
      // onCommandToggle there is no switch: nothing dead on screen.
      expect(find.text('/review [file]'), findsOneWidget);
      expect(find.byType(ReevSwitch), findsNothing);
      expect(realException(t), isNull);
    });
  });

  group('HooksSection', () {
    HookItem stopHook() => HookItem(
          event: 'Stop',
          command: 'echo done',
          raw: const {'event': 'Stop', 'command': 'echo done', 'keep': 1},
        );

    SettingsController hooksController(List<HookItem> items) =>
        SettingsController.fixture()
          ..hooks = items
          ..hooksLoad = const LoadState(LoadPhase.ready);

    testWidgets('shows loading while the hub has not answered', (t) async {
      final c = SettingsController.fixture()
        ..hooksLoad = const LoadState(LoadPhase.connecting);
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.hooks, controller: c),
        phone,
      );
      expect(find.text('Loading...'), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('enable switch calls the hub toggle', (t) async {
      bool? got;
      final c = hooksController([stopHook()])
        ..onHookToggle = (item, v) async {
          got = v;
          return null;
        };
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.hooks, controller: c),
        phone,
      );
      await t.tap(find.byType(ReevSwitch));
      await t.pumpAndSettle();
      expect(got, isFalse);
      expect(c.hooks.single.enabled, isFalse);
      expect(realException(t), isNull);
    });

    testWidgets('edit save keeps the raw keys the form does not show',
        (t) async {
      HookItem? saved;
      final c = hooksController([stopHook()])
        ..onHookSave = (editing, next) async {
          saved = next;
          return null;
        };
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.hooks, controller: c),
        phone,
      );
      final stopRow = find.text('Stop');
      await t.ensureVisible(stopRow);
      await t.pumpAndSettle();
      await t.tap(stopRow);
      await t.pumpAndSettle();
      final saveBtn = find.text('Save');
      await t.ensureVisible(saveBtn);
      await t.pumpAndSettle();
      await t.tap(saveBtn);
      await t.pumpAndSettle();
      expect(saved, isNotNull);
      expect(saved!.raw['keep'], 1);
      expect(saved!.event, 'Stop');
      expect(saved!.command, 'echo done');
      expect(realException(t), isNull);
    });

    testWidgets('workspace trust card renders and grants', (t) async {
      HookTrustItem? granted;
      final c = hooksController(const [])
        ..workspaceHookTrust = [
          const HookTrustItem(
            digest: 'abc123',
            event: 'SessionStart',
            command: './setup.sh',
          ),
        ]
        ..onHookTrustGrant = (item) async {
          granted = item;
          return null;
        }
        ..onHookTrustRefresh = () async {};
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.hooks, controller: c),
        phone,
      );
      expect(find.text('SessionStart'), findsWidgets);
      await t.tap(find.text('Trust'));
      await t.pumpAndSettle();
      expect(granted, isNotNull);
      expect(granted!.digest, 'abc123');
      expect(realException(t), isNull);
    });
  });

  group('MemorySection', () {
    testWidgets('refresh button is hidden without a hub hook', (t) async {
      final c = SettingsController.fixture()..memoryEnabled = true;
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.memory, controller: c),
        phone,
      );
      expect(find.text('Refresh'), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('refresh button appears and calls the hook when wired',
        (t) async {
      var refreshed = 0;
      final c = SettingsController.fixture()
        ..memoryEnabled = true
        ..onMemoryRefresh = () async => refreshed++;
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.memory, controller: c),
        phone,
      );
      await t.tap(find.text('Refresh'));
      await t.pumpAndSettle();
      expect(refreshed, 1);
      expect(realException(t), isNull);
    });
  });

  group('BrowserSection', () {
    testWidgets('unwired actions are present but not tappable', (t) async {
      final c = SettingsController.fixture();
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.browser, controller: c),
        phone,
      );
      // Reference BrowserSettingsSection: the import row is always rendered
      // and its action is disabled wherever the native import is missing.
      // Clear actions with no hook are still not rendered at all.
      final import = find.byType(ReevButton);
      expect(import, findsOneWidget);
      expect(t.widget<ReevButton>(import).onPressed, isNull);
      expect(find.text('Import browser data'), findsOneWidget);
      expect(find.text('Clear cache'), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('wired actions render and call their hooks', (t) async {
      var imported = 0, cleared = 0;
      final c = SettingsController.fixture()
        ..onBrowserImport = () async {
          imported++;
          return null;
        }
        ..onBrowserClearCache = () async {
          cleared++;
          return null;
        };
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.browser, controller: c),
        phone,
      );
      expect(find.byType(ReevButton), findsNWidgets(2));
      await t.tap(find.byType(ReevButton).first);
      await t.pumpAndSettle();
      expect(imported, 1);
      await t.tap(find.byType(ReevButton).last);
      await t.pumpAndSettle();
      expect(cleared, 1);
      expect(realException(t), isNull);
    });

    testWidgets('control switch reverts when the hub toggle fails',
        (t) async {
      final c = SettingsController.fixture()
        ..onBrowserControlChanged = (v) async => 'fault.service.unavailable';
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.browser, controller: c),
        phone,
      );
      expect(c.browserControlEnabled, isFalse);
      await t.tap(find.byType(ReevSwitch).first);
      await t.pumpAndSettle();
      // Failure restored the previous value.
      expect(c.browserControlEnabled, isFalse);
      expect(realException(t), isNull);
    });
  });

  group('ComputerUseSection', () {
    testWidgets('no permission status renders without a live probe',
        (t) async {
      final c = SettingsController.fixture()..computerUseEnabled = true;
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.computerUse, controller: c),
        phone,
      );
      // The old hardcoded Accessibility/Screen Recording rows are gone.
      expect(find.text('Accessibility'), findsNothing);
      expect(find.text('Screen Recording'), findsNothing);
      expect(realException(t), isNull);
    });

    testWidgets('permission rows render from the live probe only',
        (t) async {
      final c = SettingsController.fixture()
        ..computerUseEnabled = true
        ..cuaPermissions = const [
          CuaPermissionItem(
            id: 'screenRecording',
            name: 'Screen Recording',
            purpose: 'Capture the screen',
            granted: false,
          ),
        ];
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.computerUse, controller: c),
        phone,
      );
      expect(find.text('Screen Recording'), findsOneWidget);
      expect(realException(t), isNull);
    });

    testWidgets('master switch failure reverts', (t) async {
      final c = SettingsController.fixture()
        ..onComputerUseChanged = (v) async => 'fault.service.unavailable';
      await pumpAt(
        t,
        settingsApp(section: SettingsSectionId.computerUse, controller: c),
        phone,
      );
      await t.tap(find.byType(ReevSwitch).first);
      await t.pumpAndSettle();
      expect(c.computerUseEnabled, isFalse);
      expect(realException(t), isNull);
    });
  });
}
