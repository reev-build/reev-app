import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Icons, TextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  testWidgets('provider fields accept typing and Save/Add model reach the hooks', (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? saved;
    String? added;
    c.onProviderSave = (id, d) async {
      saved = d;
      return null;
    };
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
    await pumpAt(t, settingsApp(section: SettingsSectionId.modelProvider, controller: c),
        const Size(1200, 1600));
    final fields = find.byType(EditableText);
    expect(fields, findsNWidgets(4)); // name, url, key, add-model
    await t.enterText(fields.at(1), 'https://b.example/v1');
    await t.enterText(fields.at(2), 'sk-test');
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.baseUrl, 'https://b.example/v1');
    expect(saved?.apiKey, 'sk-test');
    await t.enterText(fields.at(3), 'gpt-x');
    await t.tap(find.text('Add model').last);
    await t.pumpAndSettle();
    expect(added, 'gpt-x');
    expect(realException(t), isNull);
  });

  testWidgets('model display name edit reaches onModelLabel', (t) async {
    final c = SettingsController.fixture();
    String? got;
    c.onModelLabel = (p, m, l) async {
      got = '$p/$m/$l';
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
    await pumpAt(t, settingsApp(section: SettingsSectionId.modelProvider, controller: c),
        const Size(1200, 1600));
    await t.tap(find.byIcon(Icons.edit_outlined));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField).last, 'Fast');
    await t.tap(find.text('Save').last);
    await t.pumpAndSettle();
    expect(got, 'p1/m1/Fast');
  });

  testWidgets('Files row: Grant calls the hook, granted state shows text', (t) async {
    final c = SettingsController.fixture()..allFilesAccess = false;
    var asked = 0;
    c.onRequestAllFiles = () async => asked++;
    await pumpAt(t, settingsApp(section: SettingsSectionId.general, controller: c),
        const Size(1200, 1600));
    await t.ensureVisible(find.text('Grant access'));
    await t.pumpAndSettle();
    await t.tap(find.text('Grant access'));
    expect(asked, 1);
    c.update((s) => s.allFilesAccess = true);
    await t.pumpAndSettle();
    expect(find.text('Access granted'), findsOneWidget);
  });
}
