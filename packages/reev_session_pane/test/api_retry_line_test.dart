// The retry line: what the control object has to carry for it to draw, and what
// the line reads like once it does (reference ConversationTurnGroup.tsx:141 @82a618d4,
// :203-205).
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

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
      home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c, markdownBuilder: fixtureMarkdown),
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

  testWidgets('the provider status rides in the tooltip, not in the line', (t) async {
    // Reference chat-input-toolbar/display.tsx:172-181 @82a618d4: the visible
    // label is the retry line, and `${retryLabel} · HTTP ${status}` is the
    // element's title. Our line printed the code inline, which the reference
    // never shows.
    await t.pumpWidget(app(FixtureController(
        pane(retry: const ApiRetryInfo(3, 4, statusCode: 429)))));
    await t.pump(const Duration(milliseconds: 300));
    expect(find.text('Retrying 3 of 4'), findsOneWidget);
    expect(find.textContaining('HTTP'), findsNothing);
    expect(find.byTooltip('Retrying 3 of 4 · HTTP 429'), findsOneWidget);
  });

  testWidgets('the line lives in the transcript tail, not above the composer',
      (t) async {
    // Row 85: the reference puts the retry state in the turn's own tail slot
    // (ConversationTurnGroup.tsx:208-240 @82a618d4), so it is part of the
    // scrollable conversation. Put it back above the composer and this fails,
    // because the notice would no longer be a descendant of the timeline.
    await t.pumpWidget(app(FixtureController(
        pane(retry: const ApiRetryInfo(3, 4)))));
    await t.pump(const Duration(milliseconds: 300));
    expect(
        find.descendant(
            of: find.byKey(const Key('timeline')),
            matching: find.byKey(const Key('api-retry'))),
        findsOneWidget);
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
