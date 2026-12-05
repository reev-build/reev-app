import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  // A provider configured with a URL and a key is the row that used to skip the
  // refresh: it discovered models, added them to this list, and the composer's
  // picker - which reads a different host view - kept the catalog it read at
  // start until the app restarted.
  testWidgets('discovery refreshes the catalogs for a URL-and-key provider too',
      (t) async {
    final c = SettingsController.fixture();
    var refreshes = 0;
    c.onProvidersRefresh = () async => refreshes++;
    c.onModelsDiscover = (id) async => const [
          DiscoveredModelItem(id: 'acme-fast-1', contextWindow: 128000),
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
    await t.tap(find.descendant(of: sheet, matching: find.text('acme-fast-1')));
    await t.pumpAndSettle();
    await t.tap(find.descendant(of: sheet, matching: find.text('Add selected')));
    await t.pumpAndSettle();

    expect(refreshes, 1,
        reason: 'a discovered model reaches the composer only if the picker '
            'catalog is refreshed as well, and this row has no account');
    expect(c.providers.single.models, contains('acme-fast-1'));
    expect(realException(t), isNull);
  });
}
