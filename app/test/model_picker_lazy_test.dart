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

ModelCatalog bigCatalog(int n) => ModelCatalog(
      const [ProviderOption('openai', 'ChatGPT')],
      [for (var i = 0; i < n; i++) ModelOption('openai', 'm$i', 'model $i')],
    );

Future<void> mount(WidgetTester t, ModelCatalog catalog) async {
  t.view.physicalSize = const Size(1080, 2400);
  t.view.devicePixelRatio = 2.625;
  addTearDown(t.view.reset);
  await t.pumpWidget(ProviderScope(
    overrides: [
      conversationTransportProvider.overrideWithValue(_Transport()),
      modelCatalogProvider.overrideWithValue(catalog),
    ],
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: AppL10n.delegates,
      supportedLocales: AppL10n.supportedLocales,
      locale: const Locale('en'),
      home: Scaffold(body: ModelPickerBody(sessionId: 's1', catalog: catalog)),
    ),
  ));
  await t.pump(const Duration(milliseconds: 200));
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a 2000-model catalog builds a screen of rows', (t) async {
    await mount(t, bigCatalog(2000));
    final rows = find
        .byWidgetPredicate((w) =>
            w.key is ValueKey<String> &&
            (w.key! as ValueKey<String>).value.startsWith('modelPicker.model.'))
        .evaluate()
        .length;
    expect(rows, lessThan(40), reason: '$rows model rows built for 2000');
    expect(find.text('model 0'), findsOneWidget);
    expect(find.text('model 1999'), findsNothing);
  });

  testWidgets('a short catalog builds every row (content-sized)', (t) async {
    await mount(t, bigCatalog(3));
    expect(find.text('model 0'), findsOneWidget);
    expect(find.text('model 2'), findsOneWidget);
  });
}
