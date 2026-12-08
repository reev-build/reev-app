// The panel's own tests hand it a labels object, and l10n_test pins what the
// catalog says. Neither of them touches the call site, and session_screen.dart
// is what decides whether a user reads the catalog's names or
// ContextBreakdownRowView.humanized's wire-key English ("System", "Tools",
// "Memory instructions"). A regression there - building the row with humanized,
// or passing nothing - leaves every other test green and the shipped popup
// wrong, which is the gap this closes: the names on the real screen, in both
// locales, asserted where the app renders them.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/app.dart';
import 'package:reev_app/router.dart';
import 'package:reev_app/screens/active_composer_base.dart';
import 'package:reev_app/shell/app_state.dart';
import 'package:reev_app/shell/host_services.dart' show hostRpcProvider;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_design/testing.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';
import 'support/test_sessions_index.dart';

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
          {required int beforeRowId, required int limit}) async =>
      [];
}

class _Port implements ComposerPort {
  @override
  String newCommandId() => 'c1';
  @override
  Future<SendResult> sendText(SendTextRequest r) async =>
      const SendResult(SendOutcome.accepted);
  @override
  Future<void> stop(String s) async {}
  @override
  Future<List<FileHit>> searchFiles(String w, String q) async => [];
  @override
  Future<String> uploadAttachment(String id, String n, void Function(double) p) async => 'r';
}

/// The seven sources the engine publishes, in the hub's order.
const _keys = [
  'system',
  'tools',
  'memoryInstructions',
  'summary',
  'messages',
  'meta_user_context',
  'tool_prompt',
];

/// What session/contextBreakdown answers (engine.rs:3712-3719): five measured
/// sources, and the two the engine has no block for, which it simply omits.
const _breakdown = {
  'estimatedTokens': 12700,
  'contextWindow': 200000,
  'usedPct': 6,
  'compactAtTokens': 160000,
  'messageCount': 3,
  'breakdown': {
    'summary': 0,
    'memoryInstructions': 900,
    'messages': 3300,
    'system': 1500,
    'tools': 7000,
  },
  'countedInEstimate': ['summary', 'memoryInstructions', 'messages'],
  'outsideEstimate': ['system', 'tools'],
};

/// A session with a provider-reported window, so the ring draws and the popup
/// opens. Without usage the ring only draws in the compact-glyph card style.
ConversationFrame _frame() => ConversationFrame.snapshot(
      ConversationSnapshot(
        seq: 1,
        rows: RowsWindow(window: [
          {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1', 'state': 'complete'},
          {'rowId': 2, 'kind': 'userInput', 'text': 'what is in my context', 'turnId': 't1'},
          {'rowId': 3, 'kind': 'assistantText', 'text': 'Here.', 'turnId': 't1', 'state': 'complete'},
        ], totalCount: 3, firstRowId: 1),
        rest: {
          'usage': {
            'contextWindow': {'usedTokens': 42000, 'maxTokens': 200000},
            'cache': {'hitRate': 0.9},
          },
        },
      ),
      toSeq: 1,
    );

/// Mounts the app at the session route and opens the ring's popup. Returns the
/// methods the screen asked the hub for, so a test can prove the popup's fetch
/// went through the placed route rather than a fixture.
Future<List<String>> _openPopup(WidgetTester t, {String locale = 'en'}) async {
  t.view.physicalSize = const Size(1080, 2400);
  t.view.devicePixelRatio = 3;
  addTearDown(t.view.reset);
  final tr = _Transport();
  final asked = <String>[];
  await t.pumpWidget(ProviderScope(
    overrides: [
      demoSessionsIndexOverride,
      localeProvider.overrideWith((_) => Locale(locale)),
      conversationTransportProvider.overrideWithValue(tr),
      composerPortProvider.overrideWithValue(_Port()),
      themeModeProvider.overrideWith((_) => ReevThemeMode.zaiDark),
      activeComposerBaseProvider.overrideWith((_) => (
            workspace: const WorkspaceKey('/w'),
            scope: const ComposerScope('mobile', 'host', null),
          )),
      hostRpcProvider.overrideWithValue((method, params) async {
        asked.add(method);
        return method == 'session/contextBreakdown' ? _breakdown : null;
      }),
    ],
    child: ReevApp(router: buildRouter(initialLocation: Routes.session('s1'))),
  ));
  await t.pump(const Duration(milliseconds: 400));
  tr.onFrame!('sub1', _frame());
  for (var i = 0; i < 8; i++) {
    await t.pump(const Duration(milliseconds: 150));
  }
  await t.tap(find.byKey(const ValueKey('context-usage')));
  await t.pumpAndSettle();
  return asked;
}

List<String> _renderedText(WidgetTester t) => [
      for (final w in t.widgetList<Text>(find.byType(Text)))
        if (w.data != null) w.data!,
    ];

void main() {
  setUpAll(loadReevTestFonts);

  for (final locale in ['en', 'ar']) {
    testWidgets('the session screen draws the catalog names for all seven sources ($locale)',
        (t) async {
      final asked = await _openPopup(t, locale: locale);
      expect(asked, contains('session/contextBreakdown'),
          reason: 'the popup fetches through the placed route');
      final l = await ReevL10n.delegate.load(Locale(locale));
      final labels = composerLabelsFrom(l);
      final texts = _renderedText(t);
      for (final key in _keys) {
        final expected = labels.contextSourceLabel(key);
        expect(texts, contains(expected),
            reason: 'source $key must read "$expected" on the real screen');
      }
      // The fallback's own words are the regression shape: they are what the
      // popup shows if the call site stops passing the catalog's labels. Where
      // the two differ, the fallback must not be on screen.
      for (final pair in {
        'system': 'System',
        'tools': 'Tools',
        'memoryInstructions': 'Memory instructions',
        'meta_user_context': 'Meta user context',
      }.entries) {
        final expected = labels.contextSourceLabel(pair.key);
        expect(expected, isNot(pair.value),
            reason: 'this test is meaningless if the catalog matches the fallback');
        expect(texts, isNot(contains(pair.value)),
            reason: 'the popup drew the humanized key "${pair.value}" for '
                '${pair.key} instead of the catalog name "$expected"');
      }
      // The two the wire cannot measure still say so, in the catalog's words.
      expect(texts.where((s) => s == labels.contextBreakdownUnavailable),
          hasLength(2));
    });
  }

  testWidgets('the English names are the reference copy, not just the catalog accessor',
      (t) async {
    await _openPopup(t);
    final texts = _renderedText(t);
    for (final name in const [
      'System prompt',
      'System tools',
      'Memory and instructions',
      'Summary',
      'Messages',
      'Meta context',
      'Tool prompt',
    ]) {
      expect(texts, contains(name));
    }
  });
}
