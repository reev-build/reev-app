import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_settings/src/sections/provider_catalog.dart';

import 'harness.dart';

void main() {
  testWidgets('unknown api type survives open and save unchanged', (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? saved;
    c.onProviderSave = (id, d) async {
      saved = d;
      return null;
    };
    c.providers = const [
      ProviderItem(
        id: 'p1',
        name: 'Live',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://a.example/v1',
        apiFormat: 'google-liveapi',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    // Shown as the stored type, and the supported chips cannot change it.
    expect(find.text('google-liveapi'), findsWidgets);
    await t.tap(find.text('Chat'));
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.apiFormat, 'google-liveapi');
    expect(realException(t), isNull);
  });

  testWidgets('supported api type still switches and saves', (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? saved;
    c.onProviderSave = (id, d) async {
      saved = d;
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
    await t.tap(find.text('Anthropic'));
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.apiFormat, 'anthropic-messages');
  });

  testWidgets('host templates with an unsupported api type are not offered',
      (t) async {
    final c = SettingsController.fixture();
    c.providers = const [];
    c.providerTemplates = const [
      ProviderTemplateItem(
        id: 'ok',
        name: 'Speakable Co',
        baseUrl: 'https://ok.example/v1',
        apiFormat: 'openai-chat-completions',
      ),
      ProviderTemplateItem(
        id: 'live',
        name: 'Live Only Co',
        baseUrl: 'https://live.example',
        apiFormat: 'google-liveapi',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Add provider'));
    await t.pumpAndSettle();
    expect(find.text('Speakable Co'), findsOneWidget);
    expect(find.text('Live Only Co'), findsNothing);
  });
}
