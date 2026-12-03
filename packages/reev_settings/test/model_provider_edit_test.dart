import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet, Icons, Switch;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  testWidgets('provider fields accept typing and Save reaches the hook',
      (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? saved;
    c.onProviderSave = (id, d) async {
      saved = d;
      return null;
    };
    c.providers = [
      const ProviderItem(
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
    final fields = find.byType(EditableText);
    expect(fields, findsNWidgets(3)); // name, url, key
    await t.enterText(fields.at(1), 'https://b.example/v1');
    await t.enterText(fields.at(2), 'sk-test');
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.baseUrl, 'https://b.example/v1');
    expect(saved?.apiKey, 'sk-test');
    expect(realException(t), isNull);
  });

  testWidgets('Add model opens the editor sheet and reaches onModelAdd',
      (t) async {
    final c = SettingsController.fixture();
    String? added;
    c.onModelAdd = (p, m) async {
      added = m;
      return null;
    };
    c.providers = [
      const ProviderItem(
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
    // Sheet: id, display name, context window, max output, level add, mapping.
    final sheet = find.byType(BottomSheet);
    await t.enterText(
      find.descendant(of: sheet, matching: find.byType(EditableText)).first,
      'acme-fast-1',
    );
    await t.tap(find.descendant(of: sheet, matching: find.text('Save')));
    await t.pumpAndSettle();
    expect(added, 'acme-fast-1');
    expect(realException(t), isNull);
  });

  testWidgets('model editor Save reaches onModelMetaSave and onModelLabel',
      (t) async {
    final c = SettingsController.fixture();
    String? labelGot;
    ProviderModelMeta? metaGot;
    c.onModelLabel = (p, m, l) async {
      labelGot = '$p/$m/$l';
      return null;
    };
    c.onModelMetaSave = (p, m, meta) async {
      metaGot = meta;
      return null;
    };
    c.providers = [
      const ProviderItem(
        id: 'p1',
        name: 'Mine',
        status: ProviderStatus.connected,
        models: ['m1'],
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.byTooltip('Edit model settings'));
    await t.pumpAndSettle();
    final sheet = find.byType(BottomSheet);
    final sheetFields =
        find.descendant(of: sheet, matching: find.byType(EditableText));
    // id (read-only), display name, context window, max output
    await t.enterText(sheetFields.at(1), 'Fast');
    await t.enterText(sheetFields.at(2), '128000');
    await t.enterText(sheetFields.at(3), '4096');
    await t.tap(find.descendant(of: sheet, matching: find.text('Save')));
    await t.pumpAndSettle();
    expect(labelGot, 'p1/m1/Fast');
    expect(metaGot?.contextWindow, 128000);
    expect(metaGot?.maxOutputTokens, 4096);
    expect(realException(t), isNull);
  });

  testWidgets('model enable toggle and test reach their hooks', (t) async {
    final c = SettingsController.fixture();
    final calls = <String>[];
    c.onModelSetEnabled = (p, m, v) async {
      calls.add('enable:$p/$m/$v');
      return null;
    };
    c.onModelTest = (p, m) async {
      calls.add('test:$p/$m');
      return null;
    };
    c.providers = [
      const ProviderItem(
        id: 'p1',
        name: 'Mine',
        status: ProviderStatus.connected,
        models: ['m1'],
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.byType(Switch).last);
    await t.pumpAndSettle();
    await t.tap(find.byIcon(Icons.speed));
    await t.pumpAndSettle();
    expect(calls, ['enable:p1/m1/false', 'test:p1/m1']);
    expect(realException(t), isNull);
  });

  testWidgets('Add provider opens the template picker; template prefills',
      (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? created;
    c.onProviderCreate = (d) async {
      created = d;
      return null;
    };
    c.providers = const [];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Add provider'));
    await t.pumpAndSettle();
    expect(find.text('Custom endpoint'), findsOneWidget);
    await t.tap(find.text('OpenAI'));
    await t.pumpAndSettle();
    expect(created?.baseUrl, 'https://api.openai.com/v1');
    expect(realException(t), isNull);
  });

  testWidgets('discover sheet adds selected models', (t) async {
    final c = SettingsController.fixture();
    c.onModelsDiscover = (id) async => const [
      DiscoveredModelItem(id: 'acme-a', contextWindow: 128000),
      DiscoveredModelItem(id: 'acme-b'),
    ];
    c.providers = [
      const ProviderItem(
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
    await t.tap(find.descendant(of: sheet, matching: find.text('acme-a')));
    await t.pumpAndSettle();
    await t.tap(
      find.descendant(of: sheet, matching: find.text('Add selected')),
    );
    await t.pumpAndSettle();
    expect(c.providers.single.models, ['acme-a']);
    expect(c.providers.single.metaFor('acme-a').contextWindow, 128000);
    expect(realException(t), isNull);
  });
}
