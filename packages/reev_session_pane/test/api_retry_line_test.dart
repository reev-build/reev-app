// The retry line: what the control object has to carry for it to draw, and what
// the line reads like once it does (reference ConversationTurnGroup.tsx:141 @82a618d4,
// :203-205).
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

SessionPaneState pane({ApiRetryInfo? retry}) => SessionPaneState(
      title: 'Fix login bug',
      modelLabel: 'GLM 4.6',
      apiRetry: retry,
      rows: const [
        UserInputRow('u1', text: 'Why does login fail on Android?'),
        AssistantTextRow('a1', markdown: 'I will check the auth module first.'),
      ],
    );

Widget app(SessionPaneController c, {bool ar = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      locale: Locale(ar ? 'ar' : 'en'),
      theme: ReevTheme.zaiLight(),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: SessionPane(controller: c, markdownBuilder: fixtureMarkdown),
    );

void main() {
  group('ApiRetryInfo.fromControl', () {
    test('no control, no notice', () {
      expect(ApiRetryInfo.fromControl(null), isNull);
      expect(ApiRetryInfo.fromControl('nope'), isNull);
      expect(ApiRetryInfo.fromControl(const <String, Object?>{}), isNull);
      expect(ApiRetryInfo.fromControl(const {'apiRetry': null}), isNull);
      expect(ApiRetryInfo.fromControl(const {'apiRetry': 7}), isNull);
    });

    test('attempt and budget convert to the line vocabulary', () {
      final r = ApiRetryInfo.fromControl(const {
        'apiRetry': {'nextAttempt': 3, 'maxAttempts': 5},
      });
      expect(r, isNotNull);
      expect(r!.attempt, 3);
      expect(r.maxRetries, 4);
    });

    test('the retry count never reads lower than the attempt', () {
      // maxAttempts is the policy budget; a notice that arrives with an attempt
      // past it would otherwise print "5 of 3".
      final r = ApiRetryInfo.fromControl(const {
        'apiRetry': {'nextAttempt': 5, 'maxAttempts': 3},
      });
      expect(r!.maxRetries, 5);
    });

    test('the first two attempts are hidden', () {
      for (final a in [1, 2]) {
        expect(
            ApiRetryInfo.fromControl({
              'apiRetry': {'nextAttempt': a, 'maxAttempts': 5},
            }),
            isNull);
      }
      expect(
          ApiRetryInfo.fromControl(const {
            'apiRetry': {'nextAttempt': 3, 'maxAttempts': 5},
          }),
          isNotNull);
    });

    test('no budget, no notice: the ported string needs both numbers', () {
      expect(
          ApiRetryInfo.fromControl(const {
            'apiRetry': {'nextAttempt': 3},
          }),
          isNull);
    });

    test('status and turn travel when the control object carries them', () {
      final r = ApiRetryInfo.fromControl(const {
        'apiRetry': {
          'nextAttempt': 3,
          'maxAttempts': 5,
          'statusCode': 429,
          'turnId': 't1',
        },
      });
      expect(r!.statusCode, 429);
      expect(r.turnId, 't1');
    });

    test('an absent status is absent, not zero', () {
      final r = ApiRetryInfo.fromControl(const {
        'apiRetry': {'nextAttempt': 3, 'maxAttempts': 5},
      });
      expect(r!.statusCode, isNull);
    });
  });

  testWidgets('the line draws with the attempt and the budget', (t) async {
    await t.pumpWidget(app(FixtureController(
        pane(retry: const ApiRetryInfo(3, 4)))));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('api-retry')), findsOneWidget);
    expect(find.text('Retrying 3 of 4'), findsOneWidget);
  });

  testWidgets('the provider status is appended when known', (t) async {
    await t.pumpWidget(app(FixtureController(
        pane(retry: const ApiRetryInfo(3, 4, statusCode: 429)))));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('HTTP 429'), findsOneWidget);
  });

  testWidgets('no status, no suffix', (t) async {
    await t.pumpWidget(app(FixtureController(
        pane(retry: const ApiRetryInfo(3, 4)))));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('HTTP'), findsNothing);
  });

  testWidgets('no notice, no line', (t) async {
    await t.pumpWidget(app(FixtureController(pane())));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.byKey(const Key('api-retry')), findsNothing);
  });
}
