// The model menu's effort section at the two ends of the range.
//
// Reference: chat-input-toolbar/ComposerModelMenu.tsx:141 @82a618d4 shows the section
// whenever the model has any level at all, and :205-212 draws the heading with
// no slider when it has exactly one, because a single level has no adjustable
// range - a track whose thumb cannot move reads as adjustable. Two or more
// levels draw the track (:213-345).
//
// This is the phone form of that rule: one level keeps the heading row (the
// user still sees which level the model runs at), two levels keep the track.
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

const _catalog = ModelCatalog(
  [ProviderOption('openai', 'ChatGPT')],
  [
    ModelOption('openai', 'gpt-solo', 'gpt-solo',
        thoughtLevels: ['High'],
        thoughtValues: ['high'],
        defaultThought: 'high'),
    ModelOption('openai', 'gpt-pair', 'gpt-pair',
        thoughtLevels: ['Low', 'High'],
        thoughtValues: ['low', 'high'],
        defaultThought: 'low'),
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

/// The session snapshot the picker renders against: the model the session
/// already holds, so the sheet has a selection and its effort section renders.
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

  testWidgets('one level shows the heading and no track', (t) async {
    final h = t.ensureSemantics();
    final tr = await _mount(t);
    _seed(tr, current: 'openai/gpt-solo');
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);

    // The section is present and names the level the model runs at.
    expect(find.text('Reasoning effort'), findsOneWidget);
    expect(find.text('High'), findsOneWidget);
    // No track, and nothing claiming to be a slider the user could move.
    expect(find.byKey(const ValueKey('modelPicker.effort')), findsNothing);
    expect(find.bySemanticsLabel('1/1'), findsNothing);
    expect(t.takeException(), isNull);
    h.dispose();
  });

  testWidgets('two levels still draw the track', (t) async {
    final tr = await _mount(t);
    _seed(tr, current: 'openai/gpt-pair');
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);

    expect(find.text('Reasoning effort'), findsOneWidget);
    expect(find.byKey(const ValueKey('modelPicker.effort')), findsOneWidget);
    expect(t.takeException(), isNull);
  });
}
