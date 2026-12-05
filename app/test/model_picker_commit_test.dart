// The model picker sheet's pick is a CAS command (switchModelConfig).
//
// Device finding: tapping a model in this sheet did nothing at all. The pick
// went out with no baseRevision, the transport threw ArgumentError on a CAS
// command without one, commitModelConfig caught the throw and answered false,
// and the tap was dropped in silence. The composer's own pill was fixed the
// same way (view.dart, _pickModel): read the projection revision from the
// snapshot the control already rendered against, send it, and treat a refusal
// as the only outcome that puts the pick back.
//
// This sheet draws nothing optimistically - the check mark, the effort track
// and the composer's pill all follow the session snapshot - so the three
// outcomes read as: committed leaves the pick, rejected leaves the model the
// session holds, unavailable sends nothing. None of them shows an error: a
// missing revision is not something the user caused.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/shell/model_picker.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_state/reev_state.dart';

class _Transport implements ConversationTransport, CommandTransport {
  void Function(String, ConversationFrame)? onFrame;

  /// Commands this fake was asked to send, with the CAS revision each carried.
  final commands = <String>[];
  final payloads = <Map<String, dynamic>>[];
  int? lastBaseRevision;

  /// Acks to hand back, in order. Empty means "accepted"; a test that needs a
  /// refusal pushes one instead of loosening the picker.
  final commandAcks = <CommandAckResult>[];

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

  @override
  Future<CommandAckResult> sendCommand({
    required String type,
    required String? sessionId,
    required Map<String, dynamic> payload,
    String? commandId,
    int? baseRevision,
  }) async {
    commands.add(type);
    payloads.add(payload);
    lastBaseRevision = baseRevision;
    if (commandAcks.isEmpty) {
      return CommandAckResult(commandId ?? 'cmd', 'accepted', baseRevision ?? 0);
    }
    return commandAcks.removeAt(0);
  }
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

/// The sheet is always opened over a session screen, and that screen is what
/// keeps this autoDispose provider alive and holding the snapshot the pick
/// reads. Without it every read here would start a fresh, empty controller and
/// the revision would always be null - a harness artefact, not app behaviour.
class _PickerHost extends ConsumerWidget {
  const _PickerHost();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.watch(conversationProvider('s1'));
    return Scaffold(
      body: Center(
        child: TextButton(
          key: const ValueKey('open-picker'),
          // A pushed route, not a sheet: the picker's `Navigator.pop()` needs
          // a route to close, and a full-page route keeps the whole list on
          // screen at this size. What the pick sends does not depend on the
          // container it is shown in.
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

/// The session snapshot the picker renders against: a projection revision and,
/// when [current] is given, the model the session already holds.
void _seed(_Transport tr, {int? revision, String? current, String? thought}) {
  tr.onFrame!(
      'sub1',
      ConversationFrame.snapshot(
          ConversationSnapshot(seq: 1, rest: {
            if (revision != null) 'revision': revision,
            if (current != null)
              'settings': {
                'model': {
                  'current': {
                    'ref': {
                      'providerId': current.split('/').first,
                      'modelId': current.split('/').last,
                    },
                  },
                },
                if (thought != null) 'thoughtLevel': {'current': thought},
              },
          }),
          toSeq: 1));
}

Future<void> _open(WidgetTester t) async {
  await t.tap(find.byKey(const ValueKey('open-picker')));
  // The route transition plus the picker's first build: one pump lands mid
  // animation and the list is not in the tree yet.
  await _settle(t);
}

Future<void> _settle(WidgetTester t) async {
  for (var i = 0; i < 6; i++) {
    await t.pump(const Duration(milliseconds: 100));
  }
}

void main() {
  setUpAll(loadReevTestFonts);

  testWidgets('a pick commits with the revision the sheet rendered against',
      (t) async {
    final tr = await _mount(t);
    _seed(tr, revision: 7, current: 'openai/gpt-5');
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);
    await t.tap(
        find.byKey(const ValueKey('modelPicker.model.openai.gpt-5-codex')));
    await _settle(t);
    expect(tr.commands, ['switchModelConfig']);
    expect(tr.lastBaseRevision, 7);
    expect(tr.payloads.single, {'provider': 'openai', 'model': 'gpt-5-codex'});
    expect(t.takeException(), isNull);
  });

  testWidgets('the pick carries the level the sheet showed', (t) async {
    final tr = await _mount(t);
    _seed(tr, revision: 4, current: 'openai/gpt-5', thought: 'low');
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);
    // gpt-5 has three levels. Until the user moves the track the sheet shows
    // the level a pick would send: the highest, the same default an explicit
    // pick gets (completeNewModelSelection).
    final track = find.byKey(const ValueKey('modelPicker.effort'));
    expect(track, findsOneWidget);
    expect(find.text('High'), findsOneWidget);
    // Move the effort track to its first stop, then pick the same model: the
    // command must carry the level the sheet is showing.
    await t.tapAt(t.getTopLeft(track) + const Offset(8, 12));
    await t.pump(const Duration(milliseconds: 100));
    expect(find.text('Off'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('modelPicker.model.openai.gpt-5')));
    await _settle(t);
    expect(tr.lastBaseRevision, 4);
    expect(tr.payloads.single,
        {'provider': 'openai', 'model': 'gpt-5', 'thought': 'off'});
    expect(t.takeException(), isNull);
  });

  testWidgets('a refused pick leaves the session model and says nothing',
      (t) async {
    final tr = await _mount(t);
    _seed(tr, revision: 7, current: 'openai/gpt-5');
    await t.pump(const Duration(milliseconds: 100));
    // A stale ack is not a refusal: the pick is re-sent once at the revision
    // the host decided at. A second stale ends it, so the pick never lands.
    tr.commandAcks.add(CommandAckResult('cmd', 'stale', 7));
    tr.commandAcks.add(CommandAckResult('cmd', 'stale', 7));
    await _open(t);
    await t.tap(
        find.byKey(const ValueKey('modelPicker.model.openai.gpt-5-codex')));
    await _settle(t);
    expect(tr.commands, ['switchModelConfig', 'switchModelConfig']);
    expect(tr.lastBaseRevision, 7);
    // Nothing invented for a refusal: no banner, no toast, no error text.
    expect(find.byType(SnackBar), findsNothing);
    expect(find.textContaining('fail'), findsNothing);
    // Reopening shows the model the session holds, not the refused pick: the
    // check mark is on gpt-5 and nowhere near gpt-5-codex.
    await _open(t);
    expect(
        find.descendant(
            of: find.byKey(const ValueKey('modelPicker.model.openai.gpt-5')),
            matching: find.byIcon(Icons.check)),
        findsOneWidget);
    expect(
        find.descendant(
            of: find.byKey(
                const ValueKey('modelPicker.model.openai.gpt-5-codex')),
            matching: find.byIcon(Icons.check)),
        findsNothing);
    expect(t.takeException(), isNull);
  });

  testWidgets('no revision yet: the pick is not sent and nothing is shown',
      (t) async {
    final tr = await _mount(t);
    // A snapshot without a revision: the projection has not landed yet.
    _seed(tr);
    await t.pump(const Duration(milliseconds: 100));
    await _open(t);
    await t.tap(
        find.byKey(const ValueKey('modelPicker.model.openai.gpt-5-codex')));
    await _settle(t);
    expect(tr.commands, isEmpty,
        reason: 'a CAS command with no revision cannot be sent');
    expect(find.byType(SnackBar), findsNothing);
    expect(find.textContaining('fail'), findsNothing);
    expect(t.takeException(), isNull);
  });
}
