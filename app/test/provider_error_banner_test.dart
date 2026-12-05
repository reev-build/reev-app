// The turn's provider failure is a banner above the pane, not transcript text.
//
// Device finding: a Gemini 400 printed the provider's whole JSON body as an
// ordinary assistant reply, nine wrapped lines. The failure is structured on
// the wire (`control.lastError` with phase "error"; reference:
// ConversationComposer.tsx wraps ChatErrorBanner from snapshot.control), so the
// banner is fed the engine's own kind and keeps the body behind Details/Copy.
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_app/screens/state_session_controller.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

/// The body Gemini actually returned for the failing turn: an array, which is
/// why the engine's message extractor kept the whole thing.
const geminiBody =
    '[ { "error": { "code": 400, "message": "schema at top-level requires '
    'unspecified property \'title\'", "status": "INVALID_ARGUMENT" } } ]';

StateSessionController controller() => StateSessionController(
      sessionId: 's1',
      loadOlderFn: () async {},
      stopFn: () async {},
    );

/// One snapshot carrying a control block, the way the bridge patches it.
void pushControl(StateSessionController c, Map<String, dynamic> control) {
  c.update(ConversationState(
    status: ConversationStatus.live,
    snapshot: ConversationSnapshot(
      seq: 1,
      rows: const RowsWindow(window: <Row>[
        {'rowId': 1, 'kind': 'turnHeader', 'turnId': 't1'},
        {'rowId': 2, 'kind': 'userInput', 'origin': 'realUser', 'text': 'hi', 'turnId': 't1'},
      ], totalCount: 2),
      rest: {'control': control},
    ),
  ));
}

void main() {
  late StateSessionController c;

  setUp(() => c = controller());
  tearDown(() => c.dispose());

  test('a failed turn becomes a structured error with the business line',
      () async {
    pushControl(c, {
      'phase': 'error',
      'lastError': {
        'turnId': 't1',
        'kind': 'bad_request',
        'message': geminiBody,
        'detail': geminiBody,
      },
    });
    final e = c.chatError.value;
    expect(e, isNotNull);
    expect(e!.code, '3001');
    expect(e.message, geminiBody);
    expect(e.detail, geminiBody);
    expect(e.traceId, 't1');
  });

  test('without a separate detail the body is still reachable', () async {
    // The bridge's first cut carried only the message; Details and Copy must
    // still have the provider's text rather than nothing.
    pushControl(c, {
      'phase': 'error',
      'lastError': {'turnId': 't1', 'message': geminiBody},
    });
    expect(c.chatError.value!.detail, geminiBody);
    expect(c.chatError.value!.code, isNull);
  });

  test('a null message with a body still shows the banner', () async {
    // The bridge's new shape: kind + detail, message may be null.
    pushControl(c, {
      'phase': 'error',
      'lastError': {'kind': 'unavailable', 'message': null, 'detail': geminiBody},
    });
    expect(c.chatError.value!.code, '2007');
    expect(c.chatError.value!.detail, geminiBody);
  });

  test('a later successful turn clears the failure', () async {
    pushControl(c, {
      'phase': 'error',
      'lastError': {'kind': 'bad_request', 'message': geminiBody},
    });
    expect(c.chatError.value, isNotNull);
    pushControl(c, {'phase': 'completedSuccess', 'canStop': false, 'lastError': null});
    expect(c.chatError.value, isNull);
  });

  test('a running turn clears the previous failure', () async {
    pushControl(c, {
      'phase': 'error',
      'lastError': {'kind': 'bad_request', 'message': geminiBody},
    });
    expect(c.chatError.value, isNotNull);
    pushControl(c, {'phase': 'running', 'canStop': true, 'lastError': null});
    expect(c.chatError.value, isNull);
  });

  test('the failures with their own banner keep it', () async {
    pushControl(c, {
      'phase': 'error',
      'lastError': {
        'kind': 'config',
        'message': 'Choose a model: pick one before sending',
      },
    });
    expect(c.chatError.value, isNull);
    pushControl(c, {
      'phase': 'error',
      'lastError': {
        'kind': 'reasoning-level-missing',
        'message': 'allowed: disabled, enabled',
      },
    });
    expect(c.chatError.value, isNull);
    pushControl(c, {
      'phase': 'error',
      'lastError': {
        'kind': 'budget_exceeded',
        'message': 'daily usd budget reached (5.2 of 5); approve to continue',
      },
    });
    expect(c.chatError.value, isNull);
  });

  test('a cancelled turn raises nothing', () async {
    pushControl(c, {
      'phase': 'error',
      'lastError': {'kind': 'cancelled', 'message': 'request cancelled'},
    });
    expect(c.chatError.value, isNull);
  });

  test('dismiss keeps it down for the same failure, not for a new one',
      () async {
    final failure = {
      'phase': 'error',
      'lastError': {'turnId': 't1', 'kind': 'bad_request', 'message': geminiBody},
    };
    pushControl(c, failure);
    expect(c.chatError.value, isNotNull);
    c.dismissChatError();
    expect(c.chatError.value, isNull);
    pushControl(c, failure);
    expect(c.chatError.value, isNull, reason: 'the same failure stays dismissed');
    pushControl(c, {
      'phase': 'error',
      'lastError': {
        'turnId': 't2',
        'kind': 'auth',
        'message': 'authentication failed (401): bad key',
      },
    });
    expect(c.chatError.value!.code, '1006');
  });

  testWidgets('the banner shows one line, and the body behind Details and Copy',
      (tester) async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final copied = <String>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        copied.add((call.arguments as Map)['text'] as String);
      }
      return null;
    });

    pushControl(c, {
      'phase': 'error',
      'lastError': {
        'turnId': 't1',
        'kind': 'bad_request',
        'message': geminiBody,
        'detail': geminiBody,
      },
    });

    await tester.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiLight(),
      locale: const Locale('en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: const [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(
        body: ChatErrorBanner(error: c.chatError.value!, onDismiss: c.dismissChatError),
      ),
    ));
    await tester.pumpAndSettle();

    // One ellipsized line, in the user's language, never the raw body.
    const line = 'The request parameters are invalid. Check the input and try again.';
    expect(find.text(line), findsOneWidget);
    expect(find.textContaining('INVALID_ARGUMENT'), findsNothing);
    final text = tester.widget<Text>(find.text(line));
    expect(text.maxLines, 1);
    expect(text.overflow, TextOverflow.ellipsis);

    // Details opens the raw body.
    await tester.tap(find.byKey(const Key('chat-error-details')));
    await tester.pumpAndSettle();
    expect(find.textContaining('schema at top-level'), findsOneWidget);
    await tester.tapAt(const Offset(4, 4));
    await tester.pumpAndSettle();

    // Copy carries summary, trace id and the body.
    await tester.tap(find.byKey(const Key('chat-error-copy')));
    await tester.pumpAndSettle();
    expect(copied.single, contains('schema at top-level'));
    expect(copied.single, contains('t1'));

    // Dismiss is wired to the controller.
    await tester.tap(find.byKey(const Key('chat-error-dismiss')));
    await tester.pumpAndSettle();
    expect(c.chatError.value, isNull);

    // The copy confirmation toast leaves a timer behind; run it out.
    await tester.pump(const Duration(seconds: 5));
  });
}
