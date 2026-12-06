import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// The provider list, on a phone: along the top instead of down the side.
///
/// The rail is a column beside the detail. On a 390pt screen that column costs
/// the detail 56 of its 358 usable points, so the list runs across the top and
/// the detail keeps the width. At md and up nothing moves.
void main() {
  SettingsController controller() {
    final c = SettingsController.fixture();
    c.providers = const [
      ProviderItem(
        id: 'p1',
        name: 'Z.ai GLM',
        status: ProviderStatus.connected,
        models: ['glm-4.6'],
      ),
      ProviderItem(
        id: 'p2',
        name: 'Custom API',
        status: ProviderStatus.notConfigured,
        baseUrl: 'https://a.example/v1',
        models: ['acme-fast-1'],
      ),
    ];
    return c;
  }

  testWidgets('at 390 the providers run across the top', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: controller()),
      const Size(390, 1400),
    );
    final first = find.text('Z.ai GLM').first;
    final second = find.text('Custom API').first;
    // Side by side, not stacked: same top, further along the row.
    expect(
      t.getTopLeft(second).dy,
      moreOrLessEquals(t.getTopLeft(first).dy, epsilon: 1),
      reason: 'the providers are stacked instead of running across',
    );
    expect(t.getTopLeft(second).dx, greaterThan(t.getTopLeft(first).dx));
    // The detail starts under the strip, not beside it.
    expect(
      t.getTopLeft(find.text('Z.ai GLM').last).dy,
      greaterThan(t.getBottomLeft(first).dy),
      reason: 'the detail is still beside the list',
    );
    expect(realException(t), isNull);
  });

  testWidgets('at 1200 the rail is still a column', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: controller()),
      const Size(1200, 1600),
    );
    final first = find.text('Z.ai GLM').first;
    final second = find.text('Custom API').first;
    expect(
      t.getTopLeft(second).dx,
      moreOrLessEquals(t.getTopLeft(first).dx, epsilon: 1),
      reason: 'the desktop rail must not turn into a strip',
    );
    expect(t.getTopLeft(second).dy, greaterThan(t.getTopLeft(first).dy));
    expect(realException(t), isNull);
  });

  testWidgets('tapping a provider in the strip selects it', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: controller()),
      const Size(390, 1400),
    );
    // The other provider's model row is what the detail renders, so its
    // presence is the selection landing on that provider.
    expect(find.text('acme-fast-1'), findsNothing);
    await t.tap(find.text('Custom API').first);
    await t.pumpAndSettle();
    expect(find.text('acme-fast-1'), findsOneWidget);
    expect(realException(t), isNull);
  });
}
