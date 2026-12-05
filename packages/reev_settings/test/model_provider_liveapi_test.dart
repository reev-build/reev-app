import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show BottomSheet, Switch;
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

const _live = ProviderItem(
  id: 'g1',
  name: 'Gemini Live',
  status: ProviderStatus.connected,
  baseUrl: 'https://generativelanguage.googleapis.com',
  apiFormat: 'google-liveapi',
);

Future<SettingsController> _open(WidgetTester t, List<ProviderItem> p) async {
  final c = SettingsController.fixture();
  c.providers = p;
  await pumpAt(
    t,
    settingsApp(section: SettingsSectionId.modelProvider, controller: c),
    const Size(1200, 1600),
  );
  return c;
}

void main() {
  testWidgets('Google Live is a selectable API format and saves as such',
      (t) async {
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
        baseUrl: 'https://generativelanguage.googleapis.com',
      ),
    ];
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    expect(find.byKey(const ValueKey('audio-transcription')), findsNothing);
    await t.tap(find.text('Chat (/chat/completions)'));
    await t.pumpAndSettle();
    // google-liveapi has no REST path, so its option keeps the bare title.
    await t.tap(find.text('Google Live'));
    await t.pumpAndSettle();
    expect(find.text('Google Live'), findsOneWidget);
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.apiFormat, 'google-liveapi');
    expect(realException(t), isNull);
  });

  testWidgets('audio transcription toggle: only for Live, default off',
      (t) async {
    final c = await _open(t, const [_live]);
    ProviderDraft? saved;
    c.onProviderSave = (id, d) async {
      saved = d;
      return null;
    };
    final sw = find.byKey(const ValueKey('audio-transcription'));
    expect(sw, findsOneWidget);
    expect(t.widget<Switch>(sw).value, isFalse);
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.audioTranscription, isFalse);
    expect(saved?.apiFormat, 'google-liveapi');
  });

  testWidgets('audio transcription on is saved, and read back from the item',
      (t) async {
    final c = await _open(t, const [_live]);
    ProviderDraft? saved;
    c.onProviderSave = (id, d) async {
      saved = d;
      return null;
    };
    await t.tap(find.byKey(const ValueKey('audio-transcription')));
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.audioTranscription, isTrue);

    final c2 = await _open(t, [
      _live.copyWith(audioTranscription: true),
    ]);
    expect(c2.providers.single.audioTranscription, isTrue);
    expect(
      t.widget<Switch>(find.byKey(const ValueKey('audio-transcription'))).value,
      isTrue,
    );
  });

  testWidgets('Gemini Live template is offered with the path-less base',
      (t) async {
    final c = SettingsController.fixture();
    c.providers = const [];
    ProviderDraft? created;
    c.onProviderCreate = (d) async {
      created = d;
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.modelProvider, controller: c),
      const Size(1200, 1600),
    );
    await t.tap(find.text('Add provider'));
    await t.pumpAndSettle();
    expect(find.text('Google Gemini'), findsOneWidget);
    await t.tap(find.text('Google Gemini Live'));
    await t.pumpAndSettle();
    expect(created?.apiFormat, 'google-liveapi');
    expect(created?.baseUrl, 'https://generativelanguage.googleapis.com');
    expect(created?.audioTranscription, isFalse);
  });

  testWidgets('Discover sends google-liveapi and lists the result', (t) async {
    final c = await _open(t, const [_live]);
    ProviderDraft? seen;
    c.onModelsDiscoverDraft = (id, d) async {
      seen = d;
      return const [DiscoveredModelItem(id: 'live-model-a')];
    };
    await t.tap(find.text('Discover models'));
    await t.pumpAndSettle();
    expect(seen?.apiFormat, 'google-liveapi');
    expect(seen?.baseUrl, 'https://generativelanguage.googleapis.com');
    expect(find.text('live-model-a'), findsOneWidget);
  });

  testWidgets('free model id entry works on a Live provider', (t) async {
    final c = await _open(t, const [_live]);
    String? added;
    c.onModelAdd = (p, m) async {
      added = m;
      return null;
    };
    await t.tap(find.text('Add model'));
    await t.pumpAndSettle();
    final sheet = find.byType(BottomSheet);
    await t.enterText(
      find.descendant(of: sheet, matching: find.byType(EditableText)).first,
      'models/gemini-live-anything',
    );
    await t.tap(find.descendant(of: sheet, matching: find.text('Save')));
    await t.pumpAndSettle();
    expect(added, 'models/gemini-live-anything');
    expect(realException(t), isNull);
  });
}
