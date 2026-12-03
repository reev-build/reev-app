import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

SettingsController _controller() {
  final c = SettingsController.fixture();
  c.providers = const [
    ProviderItem(
      id: 'p1',
      name: 'Z.ai GLM',
      status: ProviderStatus.connected,
      baseUrl: 'https://api.z.ai/api/paas/v4',
      apiFormat: 'openai-chat-completions',
      apiKeySet: true,
      models: ['glm-4.6', 'glm-4.5-air'],
      modelLabels: {'glm-4.6': 'GLM 4.6'},
      modelMeta: {
        'glm-4.6': ProviderModelMeta(contextWindow: 200000),
        'glm-4.5-air': ProviderModelMeta(contextWindow: 128000, enabled: false),
      },
    ),
    ProviderItem(
      id: 'p2',
      name: 'Custom API',
      status: ProviderStatus.notConfigured,
      baseUrl: 'https://a.example/v1',
      models: ['acme-fast-1'],
      modelMeta: {'acme-fast-1': ProviderModelMeta(contextWindow: 128000)},
    ),
  ];
  c.onModelsDiscover = (id) async => const [
    DiscoveredModelItem(
      id: 'acme-a',
      contextWindow: 128000,
      inputLabel: 'text',
      outputLabel: 'text',
    ),
    DiscoveredModelItem(id: 'acme-b', inputLabel: 'text, image'),
  ];
  return c;
}

void main() {
  const phone = Size(390, 844);

  testWidgets('models page: provider detail (en dark)', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.modelProvider,
        controller: _controller(),
      ),
      phone,
    );
    await expectLater(
      find.byType(SettingsPage),
      matchesGoldenFile('goldens/model_provider_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('models page: provider detail (ar dark)', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.modelProvider,
        rtl: true,
        controller: _controller(),
      ),
      phone,
    );
    await expectLater(
      find.byType(SettingsPage),
      matchesGoldenFile('goldens/model_provider_ar_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('models page: template picker', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.modelProvider,
        controller: _controller(),
      ),
      phone,
    );
    await t.tap(find.text('Add provider'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(SettingsPage),
      matchesGoldenFile('goldens/model_provider_picker_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('models page: model editor sheet', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.modelProvider,
        controller: _controller(),
      ),
      phone,
    );
    await t.ensureVisible(find.text('Add model'));
    await t.pumpAndSettle();
    await t.tap(find.text('Add model'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/model_provider_model_editor_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });

  testWidgets('models page: discover models sheet', (t) async {
    await pumpAt(
      t,
      settingsApp(
        section: SettingsSectionId.modelProvider,
        controller: _controller(),
      ),
      phone,
    );
    await t.ensureVisible(find.text('Discover models'));
    await t.pumpAndSettle();
    await t.tap(find.text('Discover models'));
    await t.pumpAndSettle();
    await expectLater(
      find.byType(MaterialApp).first,
      matchesGoldenFile('goldens/model_provider_discover_en_dark_390.png'),
    );
    expect(realException(t), isNull);
  });
}
