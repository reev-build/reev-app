import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/model_picker.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

class _Transport implements ConversationTransport {
  @override
  Future<SubscribeAck> subscribe(String sessionId,
          {int? sinceSeq,
          bool forceSnapshot = false,
          required void Function(String, ConversationFrame) onFrame}) async =>
      const SubscribeAck('sub1');
  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async => [];
}

const _catalog = ModelCatalog(
  [ProviderOption('openai', 'ChatGPT'), ProviderOption('deepseek', 'DeepSeek')],
  [
    ModelOption('openai', 'gpt-5-codex', 'gpt-5-codex'),
    ModelOption('openai', 'gpt-5', 'gpt-5',
        thoughtLevels: ['Off', 'Low', 'High'],
        thoughtValues: ['off', 'low', 'high'],
        defaultThought: 'low'),
    ModelOption('deepseek', 'deepseek-v3.2', 'deepseek-v3.2'),
  ],
);

Future<void> _mount(WidgetTester t) async {
  t.view.physicalSize = const Size(1080, 2400);
  t.view.devicePixelRatio = 2.625;
  addTearDown(t.view.reset);
  await t.pumpWidget(ProviderScope(
    overrides: [
      conversationTransportProvider.overrideWithValue(_Transport()),
      modelCatalogProvider.overrideWithValue(_catalog),
    ],
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: AppL10n.delegates,
      supportedLocales: AppL10n.supportedLocales,
      locale: const Locale('en'),
      home: Scaffold(
        body: ModelPickerBody(sessionId: 's1', catalog: _catalog),
      ),
    ),
  ));
  await t.pump(const Duration(milliseconds: 200));
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('lists the active provider and switches with the provider row',
      (t) async {
    await _mount(t);
    expect(find.text('gpt-5-codex'), findsOneWidget);
    expect(find.text('deepseek-v3.2'), findsNothing);
    await t.tap(find.byKey(const ValueKey('modelPicker.provider.deepseek')));
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('deepseek-v3.2'), findsOneWidget);
    expect(find.text('gpt-5-codex'), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('search filters the provider list', (t) async {
    await _mount(t);
    await t.enterText(find.byKey(const ValueKey('modelPicker.search')), 'codex');
    await t.pump(const Duration(milliseconds: 200));
    expect(find.text('gpt-5-codex'), findsOneWidget);
    expect(find.text('gpt-5'), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('effort slider appears only for a model with thought levels',
      (t) async {
    await _mount(t);
    // Nothing selected in this harness, so no effort control.
    expect(find.byKey(const ValueKey('modelPicker.effort')), findsNothing);
    expect(find.text('Reasoning effort'), findsNothing);
    expect(t.takeException(), isNull);
  });
}
