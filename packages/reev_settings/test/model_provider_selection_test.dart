import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

void main() {
  const alpha = ProviderItem(
    id: 'alpha',
    name: 'Alpha',
    status: ProviderStatus.connected,
    baseUrl: 'https://alpha.invalid/v1',
    models: ['alpha-one'],
  );
  const beta = ProviderItem(
    id: 'beta',
    name: 'Beta',
    status: ProviderStatus.connected,
    baseUrl: 'https://beta.invalid/v1',
    models: ['beta-one'],
  );

  Future<SettingsController> mount(WidgetTester t) async {
    final c = SettingsController.fixture();
    c.providers = const [alpha, beta];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    return c;
  }

  testWidgets('the page shows the provider that was picked in the rail', (t) async {
    await mount(t);
    expect(find.text('alpha-one'), findsOneWidget);
    await t.tap(find.text('Beta').first);
    await t.pumpAndSettle();
    expect(find.text('beta-one'), findsOneWidget);
    expect(find.text('alpha-one'), findsNothing);
  });

  testWidgets('a selection naming a missing provider does not show another provider',
      (t) async {
    final c = await mount(t);
    await t.tap(find.text('Beta').first);
    await t.pumpAndSettle();
    expect(find.text('beta-one'), findsOneWidget);

    // The selected provider disappears from the list under the page.
    c.update((s) => s.providers = const [alpha]);
    await t.pumpAndSettle();
    expect(find.text('alpha-one'), findsNothing,
        reason: 'writes from this page would land on Alpha while the user picked Beta');
    expect(find.text('beta-one'), findsNothing);

    // Picking from the rail is the explicit way back.
    await t.tap(find.text('Alpha').first);
    await t.pumpAndSettle();
    expect(find.text('alpha-one'), findsOneWidget);
    expect(realException(t), isNull);
  });
}
