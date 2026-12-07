// The model row declares what the model can take, the way the reference's
// ModelInputCapabilityBadge does (rendered from ProviderFormControls.tsx:267 @82a618d4).
//
// The fact comes from the rule's inputFormat, which provider_hub._metaOf parses
// into inputModalities. A model that takes images says so on its row; a model
// that does not carries no badge at all, rather than a dimmed one, because a
// capability that is absent is not a capability that is switched off.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const _visionProvider = ProviderItem(
  id: 'p1',
  name: 'Mine',
  status: ProviderStatus.connected,
  baseUrl: 'https://a.example/v1',
  models: ['vision-model', 'text-model'],
  modelMeta: {
    'vision-model': ProviderModelMeta(inputModalities: {'text', 'image'}),
    'text-model': ProviderModelMeta(),
  },
);

const _textOnlyProvider = ProviderItem(
  id: 'p1',
  name: 'Mine',
  status: ProviderStatus.connected,
  baseUrl: 'https://a.example/v1',
  models: ['text-model'],
  modelMeta: {'text-model': ProviderModelMeta()},
);

Future<ReevL10n> _pump(WidgetTester t, ProviderItem provider) async {
  final l = await ReevL10n.delegate.load(const Locale('en'));
  final c = SettingsController.fixture();
  c.providers = [provider];
  await pumpAt(
    t,
    settingsApp(section: SettingsSectionId.modelProvider, controller: c),
    const Size(390, 1600),
  );
  return l;
}

void main() {
  testWidgets('a model that takes images carries the vision badge', (t) async {
    final l = await _pump(t, _visionProvider);

    // One badge, on the row that declares image input - the text-only model
    // beside it carries none.
    expect(find.text(l.modelCapabilityVision), findsOneWidget);
    expect(find.text('vision-model'), findsOneWidget);
    expect(find.text('text-model'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('a text-only model carries no badge, not a dimmed one', (t) async {
    final l = await _pump(t, _textOnlyProvider);

    expect(find.text('text-model'), findsOneWidget);
    expect(find.text(l.modelCapabilityVision), findsNothing);
    expect(realException(t), isNull);
  });
}
