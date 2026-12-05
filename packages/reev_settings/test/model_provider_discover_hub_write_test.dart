import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// What a discovered model sends to the hub when it is added: the add, then a
/// partial patch holding only the fields discovery returned.
void main() {
  Future<void> pumpDiscover(
    WidgetTester t, {
    required List<String> log,
    List<Map<String, Object?>>? patches,
    String? addError,
  }) async {
    final c = SettingsController.fixture();
    c.onModelsDiscover = (id) async => const [
          DiscoveredModelItem(
            id: 'full',
            contextWindow: 1048576,
            maxOutputTokens: 8192,
            inputModalities: ['text', 'pdf', 'image'],
          ),
          DiscoveredModelItem(id: 'ctx-only', contextWindow: 32000),
          DiscoveredModelItem(id: 'bare'),
        ];
    c.onModelAdd = (p, m) async {
      log.add('add:$m');
      return addError;
    };
    c.onModelConfigPatch = (p, m, patch) async {
      log.add('patch:$m');
      patches?.add({'model': m, ...patch});
      return null;
    };
    c.onModelMetaSave = (p, m, meta) async {
      log.add('metaSave:$m');
      return null;
    };
    c.providers = const [
      ProviderItem(
        id: 'p1',
        name: 'Mine',
        status: ProviderStatus.connected,
        baseUrl: 'https://a.example/v1',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Discover models'));
    await t.pumpAndSettle();
    final sheet = find.byType(BottomSheet);
    for (final id in ['full', 'ctx-only', 'bare']) {
      await t.tap(find.descendant(of: sheet, matching: find.text(id)));
    }
    await t.pumpAndSettle();
    await t.tap(find.descendant(of: sheet, matching: find.text('Add selected')));
    await t.pumpAndSettle();
  }

  testWidgets('each added model is written to the hub with only what discovery returned',
      (t) async {
    final log = <String>[];
    final patches = <Map<String, Object?>>[];
    await pumpDiscover(t, log: log, patches: patches);

    // Add first, then the patch; a bare row has no patch at all.
    expect(log, [
      'add:full',
      'patch:full',
      'add:ctx-only',
      'patch:ctx-only',
      'add:bare',
    ]);
    expect(patches, [
      {
        'model': 'full',
        'contextWindow': 1048576,
        'maxOutputTokens': 8192,
        'inputModalities': ['image', 'pdf', 'text'],
      },
      {'model': 'ctx-only', 'contextWindow': 32000},
    ]);
    // The patch never carries a key the row did not have, and the full-overwrite
    // writer is not used for discovered rows.
    expect(patches[1].containsKey('maxOutputTokens'), isFalse);
    expect(patches[1].containsKey('inputModalities'), isFalse);
    expect(log.any((e) => e.startsWith('metaSave:')), isFalse);
    expect(realException(t), isNull);
  });

  testWidgets('a failed add writes no metadata', (t) async {
    final log = <String>[];
    await pumpDiscover(t, log: log, addError: 'boom');
    expect(log.where((e) => e.startsWith('patch:')), isEmpty);
    expect(log.where((e) => e.startsWith('metaSave:')), isEmpty);
  });

  Future<void> addManually(
    WidgetTester t, {
    required List<String> log,
    List<ProviderModelMeta>? metas,
    String? addError,
  }) async {
    final c = SettingsController.fixture();
    c.onModelAdd = (p, m) async {
      log.add('add:$m');
      return addError;
    };
    c.onModelMetaSave = (p, m, meta) async {
      log.add('metaSave:$m');
      metas?.add(meta);
      return null;
    };
    c.onModelConfigPatch = (p, m, patch) async {
      log.add('patch:$m');
      return null;
    };
    c.providers = const [
      ProviderItem(
        id: 'p1',
        name: 'Mine',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://a.example/v1',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Add model'));
    await t.pumpAndSettle();
    final sheet = find.byType(BottomSheet);
    final fields =
        find.descendant(of: sheet, matching: find.byType(EditableText));
    // id, display name, context window, max output
    await t.enterText(fields.at(0), 'acme-fast-1');
    await t.enterText(fields.at(2), '64000');
    await t.tap(find.descendant(of: sheet, matching: find.text('Save')));
    await t.pumpAndSettle();
  }

  testWidgets('a manually added model saves the editor values after the add',
      (t) async {
    final log = <String>[];
    final metas = <ProviderModelMeta>[];
    await addManually(t, log: log, metas: metas);
    expect(log, ['add:acme-fast-1', 'metaSave:acme-fast-1']);
    expect(metas.single.contextWindow, 64000);
    expect(log.any((e) => e.startsWith('patch:')), isFalse);
    expect(realException(t), isNull);
  });

  testWidgets('a manual add that fails saves no metadata', (t) async {
    final log = <String>[];
    await addManually(t, log: log, addError: 'boom');
    expect(log, ['add:acme-fast-1']);
  });
}
