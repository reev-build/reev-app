import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

ProviderItem provider({String id = 'p1', String name = 'Mine'}) => ProviderItem(
      id: id,
      name: name,
      status: ProviderStatus.notConfigured,
      baseUrl: 'https://a.example/v1',
    );

void main() {
  testWidgets('Test connection runs before any model exists, on the typed draft',
      (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? seen;
    c.onModelsDiscoverDraft = (id, d) async {
      seen = d;
      return const [DiscoveredModelItem(id: 'm1'), DiscoveredModelItem(id: 'm2')];
    };
    c.providers = [provider()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    expect(find.text('Test connection'), findsOneWidget);
    final fields = find.byType(EditableText);
    await t.enterText(fields.at(1), 'https://b.example/v1/');
    await t.enterText(fields.at(2), 'sk-live');
    await t.pump();
    await t.tap(find.text('Test connection'));
    await t.pumpAndSettle();
    expect(seen?.baseUrl, 'https://b.example/v1'); // normalised, not raw
    expect(seen?.apiKey, 'sk-live');
    expect(seen?.apiFormat, 'openai-chat-completions');
    expect(find.text('Connected to Mine'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('a failing connection shows the host reason with the provider',
      (t) async {
    final c = SettingsController.fixture();
    c.onModelsDiscoverDraft = (id, d) async =>
        throw Exception('401 invalid api key');
    c.providers = [provider()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Test connection'));
    await t.pumpAndSettle();
    expect(
      find.text('Connection failed for Mine: 401 invalid api key'),
      findsOneWidget,
    );
    expect(find.text('Connected to Mine'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('an empty model list counts as not connected', (t) async {
    final c = SettingsController.fixture();
    c.onModelsDiscoverDraft = (id, d) async => const [];
    c.providers = [provider()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Test connection'));
    await t.pumpAndSettle();
    expect(find.text('Connected to Mine'), findsNothing);
    expect(find.textContaining('Connection failed for Mine'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('without a discovery hook the action reports it plainly',
      (t) async {
    final c = SettingsController.fixture();
    c.providers = [provider()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Test connection'));
    await t.pumpAndSettle();
    expect(
      find.textContaining('Connection failed for Mine'),
      findsOneWidget,
    );
    expect(
      find.textContaining('unavailable for connectivity testing'),
      findsOneWidget,
    );
    expect(realException(t), isNull);
  });

  testWidgets('base URL gets an inline hint while typing and loses it when valid',
      (t) async {
    final c = SettingsController.fixture();
    c.providers = [provider()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    const hint = 'Enter a full URL, like https://api.example.com/v1';
    expect(find.text(hint), findsNothing);
    final fields = find.byType(EditableText);
    await t.enterText(fields.at(1), 'api.example.com');
    await t.pump();
    expect(find.text(hint), findsOneWidget);
    await t.enterText(fields.at(1), 'https://api.example.com/v1');
    await t.pump();
    expect(find.text(hint), findsNothing);
    // Empty is allowed: the provider may inherit an endpoint.
    await t.enterText(fields.at(1), '');
    await t.pump();
    expect(find.text(hint), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('Save normalises the base URL and never blocks on a bad one',
      (t) async {
    final c = SettingsController.fixture();
    final saved = <String>[];
    c.onProviderSave = (id, d) async {
      saved.add(d.baseUrl);
      return null;
    };
    c.providers = [provider()];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    final fields = find.byType(EditableText);
    // Trailing slashes drop.
    await t.enterText(fields.at(1), 'https://b.example/v1//');
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved.last, 'https://b.example/v1');
    // A doubled scheme://host collapses (reference ProviderDraftSave.ts).
    await t.enterText(
      fields.at(1),
      'https://b.example/v1/https://b.example/v1',
    );
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved.last, 'https://b.example/v1');
    // A value the host will reject is still handed over as typed.
    await t.enterText(fields.at(1), 'not a url');
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved.last, 'not a url');
    expect(realException(t), isNull);
  });

  testWidgets('Remove key is offered only with a stored key and clears it',
      (t) async {
    final c = SettingsController.fixture();
    ProviderDraft? seen;
    c.onProviderRemoveKey = (id, d) async {
      seen = d;
      return null;
    };
    c.providers = [
      ProviderItem(
        id: 'p1',
        name: 'Mine',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://a.example/v1',
        apiKeySet: true,
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    expect(find.text('Remove key'), findsOneWidget);
    await t.tap(find.text('Remove key'));
    await t.pumpAndSettle();
    expect(seen?.baseUrl, 'https://a.example/v1');
    expect(seen?.apiKey, ''); // the clear signal, not a new key
    // Locally the provider no longer reports a key, so the action goes away
    // and the disabled hint takes its place.
    expect(find.text('Remove key'), findsNothing);
    expect(find.text('Set an API key to enable this provider.'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('Remove key is hidden when no key is stored', (t) async {
    final c = SettingsController.fixture();
    c.onProviderRemoveKey = (id, d) async => null;
    c.providers = [provider()]; // apiKeySet false
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    expect(find.text('Remove key'), findsNothing);
    expect(realException(t), isNull);
  });

  testWidgets('a failed Remove key keeps the key and shows the host reason',
      (t) async {
    final c = SettingsController.fixture();
    c.onProviderRemoveKey = (id, d) async => 'permission denied';
    c.providers = [
      ProviderItem(
        id: 'p1',
        name: 'Mine',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://a.example/v1',
        apiKeySet: true,
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Remove key'));
    await t.pumpAndSettle();
    expect(find.text('permission denied'), findsOneWidget);
    expect(find.text('Remove key'), findsOneWidget); // still there
    expect(realException(t), isNull);
  });

  testWidgets('Get API key link renders and passes the template URL on',
      (t) async {
    final c = SettingsController.fixture();
    String? opened;
    c.onLaunchUrl = (url) async => opened = url;
    c.providers = [
      const ProviderItem(
        id: 'p1',
        name: 'Z.ai',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://api.z.ai/api/paas/v4',
        apiFormat: 'openai-chat-completions',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    expect(find.text('Get API key'), findsOneWidget);
    await t.tap(find.text('Get API key'));
    await t.pumpAndSettle();
    expect(opened, 'https://z.ai/manage-apikey/apikey-list');
    expect(realException(t), isNull);
  });

  testWidgets('no Get API key link when nothing can open it', (t) async {
    final c = SettingsController.fixture(); // onLaunchUrl stays null
    c.providers = [
      const ProviderItem(
        id: 'p1',
        name: 'Z.ai',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://api.z.ai/api/paas/v4',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    expect(find.text('Get API key'), findsNothing);
    expect(realException(t), isNull);
  });
}
