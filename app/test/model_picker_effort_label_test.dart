// The word the effort row shows for a level.
//
// Reference: chat-input-toolbar/thoughtLevelLabels.ts maps a wire level through
// the shared word table and shows the provider's own name only when the table
// has no entry; ComposerModelMenu.tsx:205-224 @82a618d4 renders that word. The session
// snapshot carries the level id as both value and label (the directory builds
// {value, label} from the provider string), so the row must resolve the word
// itself rather than print the id.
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
  void Function(String, ConversationFrame)? onFrame;

  @override
  Future<SubscribeAck> subscribe(String sessionId,
      {int? sinceSeq,
      bool forceSnapshot = false,
      required void Function(String, ConversationFrame) onFrame}) async {
    this.onFrame = onFrame;
    return const SubscribeAck('sub1');
  }

  @override
  Future<void> unsubscribe(String id) async {}
  @override
  Future<void> recover(String id, {required int fromSeq}) async {}
  @override
  Future<List<Row>> rowsRange(String sessionId,
          {required int beforeRowId, required int limit}) async => [];
}

/// The shape the session snapshot actually carries: the level id in both
/// fields, as directory.rs:533 builds it from the provider's own string.
const _catalog = ModelCatalog(
  [ProviderOption('openai', 'ChatGPT')],
  [
    ModelOption('openai', 'gpt-raw', 'gpt-raw',
        thoughtLevels: ['low', 'medium', 'high'],
        thoughtValues: ['low', 'medium', 'high'],
        defaultThought: 'medium'),
    ModelOption('openai', 'gpt-unknown', 'gpt-unknown',
        thoughtLevels: ['turbo'],
        thoughtValues: ['turbo'],
        defaultThought: 'turbo'),
  ],
);

class _PickerHost extends ConsumerWidget {
  const _PickerHost();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.watch(conversationProvider('s1'));
    return Scaffold(
      body: Center(
        child: TextButton(
          key: const ValueKey('open-picker'),
          onPressed: () => Navigator.of(context).push<void>(
            MaterialPageRoute<void>(
              builder: (_) => const Scaffold(
                  body: ModelPickerBody(sessionId: 's1', catalog: _catalog)),
            ),
          ),
          child: const Text('open'),
        ),
      ),
    );
  }
}

Future<_Transport> _mount(WidgetTester t) async {
  t.view.physicalSize = const Size(1080, 2400);
  t.view.devicePixelRatio = 2.625;
  addTearDown(t.view.reset);
  final transport = _Transport();
  await t.pumpWidget(ProviderScope(
    overrides: [
      conversationTransportProvider.overrideWithValue(transport),
      modelCatalogProvider.overrideWithValue(_catalog),
    ],
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      localizationsDelegates: AppL10n.delegates,
      supportedLocales: AppL10n.supportedLocales,
      locale: const Locale('en'),
      home: const _PickerHost(),
    ),
  ));
  await t.pump(const Duration(milliseconds: 200));
  return transport;
}

void _seed(_Transport tr, {required String current}) {
  final pid = current.split('/').first;
  final mid = current.split('/').last;
  tr.onFrame!(
      'sub1',
      ConversationFrame.snapshot(
          ConversationSnapshot(seq: 1, rest: {
        'revision': 3,
        'settings': {
          'model': {
            'current': {
              'ref': {'providerId': pid, 'modelId': mid},
            },
          },
        },
      }),
      toSeq: 1));
}

Future<void> _open(WidgetTester t) async {
  await t.tap(find.byKey(const ValueKey('open-picker')));
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a raw level id is shown as its word', (t) async {
    final tr = await _mount(t);
    _seed(tr, current: 'openai/gpt-raw');
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);

    expect(find.text('Reasoning effort'), findsOneWidget);
    // Highest level is what the row shows before a pick; the table's word.
    expect(find.text('High'), findsOneWidget);
    // Not the raw id the snapshot carried.
    expect(find.text('high'), findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('a level the table does not know still shows its name', (t) async {
    final tr = await _mount(t);
    _seed(tr, current: 'openai/gpt-unknown');
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);

    expect(find.text('Reasoning effort'), findsOneWidget);
    // Fallback path: never blank, never a substituted word.
    expect(find.text('turbo'), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
