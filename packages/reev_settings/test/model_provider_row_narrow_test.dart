import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Icons;
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

/// A model row on a phone: the name has to be readable. Four action controls
/// (test, edit, delete, switch) in the same line as the name left it about
/// 16px wide, so the row read "GP..." over "gpt..." and two models looked the
/// same. Reference ProviderFormControls.tsx:245-249 @82a618d4: below md the name takes
/// the first line and the actions move to a second line.
void main() {
  SettingsController controller() {
    final c = SettingsController.fixture();
    c.providers = const [
      ProviderItem(
        id: 'p1',
        name: 'ChatGPT plan',
        status: ProviderStatus.connected,
        models: ['gpt-6-luna', 'gpt-5.5'],
        modelLabels: {'gpt-6-luna': 'GPT-6 Luna', 'gpt-5.5': 'GPT-5.5'},
        modelMeta: {
          'gpt-6-luna': ProviderModelMeta(contextWindow: 272000),
          'gpt-5.5': ProviderModelMeta(contextWindow: 272000),
        },
      ),
    ];
    return c;
  }

  double intrinsicWidth(WidgetTester t, Finder f) {
    final w = t.widget<Text>(f.first);
    final tp = TextPainter(
      text: TextSpan(text: w.data, style: w.style),
      textDirection: TextDirection.ltr,
      textScaler: MediaQuery.of(t.element(f.first)).textScaler,
    )..layout();
    return tp.width;
  }

  testWidgets('at 390 the name owns its line and is not clipped', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: controller()),
      const Size(390, 1400),
    );
    final title = find.text('GPT-6 Luna');
    expect(title, findsOneWidget);
    // The row's own delete button: the provider card has its own switch above,
    // so the model row's action group is identified by an icon only it carries.
    final action = find.byIcon(Icons.delete_outline).first;

    // The name is painted whole: no ellipsis eating it down to "GP...".
    expect(
      t.getSize(title).width,
      greaterThanOrEqualTo(intrinsicWidth(t, title) - 0.5),
      reason: 'the name is clipped instead of shown',
    );
    // The actions are on their own line, under the name.
    expect(
      t.getTopLeft(action).dy,
      greaterThan(t.getBottomLeft(title).dy),
      reason: 'the actions share the line with the name, so the name has no room',
    );
  });

  testWidgets('at 1200 the row is still one line', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: controller()),
      const Size(1200, 1600),
    );
    final title = find.text('GPT-6 Luna');
    final action = find.byIcon(Icons.delete_outline).first;
    expect(
      t.getTopLeft(action).dx,
      greaterThan(t.getTopRight(title).dx),
      reason: 'desktop geometry moved: the actions belong beside the name',
    );
    expect(t.getSize(title).width, greaterThanOrEqualTo(intrinsicWidth(t, title) - 0.5));
    expect(realException(t), isNull);
  });
}
