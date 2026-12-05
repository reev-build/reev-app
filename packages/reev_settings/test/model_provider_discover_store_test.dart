import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  testWidgets('discovery stores the metadata the hub returned, and nothing more',
      (t) async {
    final c = SettingsController.fixture();
    c.onModelsDiscover = (id) async => const [
          DiscoveredModelItem(
            id: 'gemini-live',
            contextWindow: 1048576,
            maxOutputTokens: 8192,
            inputModalities: ['text', 'image', 'audio', 'pdf'],
            inputLabel: 'text, image, audio, document',
            outputLabel: 'text',
          ),
          DiscoveredModelItem(id: 'bare-model'),
        ];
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
    await t.tap(find.descendant(of: sheet, matching: find.text('gemini-live')));
    await t.tap(find.descendant(of: sheet, matching: find.text('bare-model')));
    await t.pumpAndSettle();
    await t.tap(find.descendant(of: sheet, matching: find.text('Add selected')));
    await t.pumpAndSettle();

    final live = c.providers.single.metaFor('gemini-live');
    expect(live.contextWindow, 1048576);
    expect(live.maxOutputTokens, 8192);
    expect(live.inputModalities, {'text', 'image', 'audio', 'pdf'});
    expect(live.reasoningLevels, isEmpty);

    // Nothing was returned for this one, so nothing beyond the app's own
    // defaults is stored.
    final bare = c.providers.single.metaFor('bare-model');
    expect(bare.contextWindow, isNull);
    expect(bare.maxOutputTokens, isNull);
    expect(bare.inputModalities, {'text'});
    expect(bare.reasoningLevels, isEmpty);
    expect(realException(t), isNull);
  });
}
