// The like / dislike pair on a complete assistant answer.
//
// Behaviour contract, from the reference (ConversationRowView.tsx:1528-1549 @82a618d4):
// state comes off the row; re-tapping the lit one
// sends null so like -> dislike is one dispatch; a dispatch that does not land
// returns the pair to what the row says; and only a complete row carries the
// pair at all.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import 'support/shipped_rows.dart';

Widget _app(SessionPaneController c,
    {bool rtl = false, SessionPaneHost? host}) {
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ReevTheme.zaiLight(),
    locale: Locale(rtl ? 'ar' : 'en'),
    supportedLocales: const [Locale('en'), Locale('ar')],
    localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
    home: SessionPane(rowBuilder: shippedRowBuilder(), controller: c, host: host ?? const SessionPaneHost()),
  );
}

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412, 915);
  t.view.devicePixelRatio = 1.0;
  addTearDown(t.view.reset);
}

FixtureController _fixture({AssistantFeedback? feedback, AssistantTextState? state}) =>
    FixtureController(SessionPaneState(
      title: 'r',
      modelLabel: 'm',
      rows: [
        UserInputRow('u1', text: 'hello'),
        AssistantTextRow('a1',
            markdown: 'answer body',
            state: state,
            timeLabel: '01:00 PM',
            feedback: feedback),
      ],
    ));

/// Records every dispatch and answers with [landed] (or throws when [throws]).
class _Sink {
  _Sink({this.landed = true, this.throws = false});
  final bool landed;
  final bool throws;
  final calls = <(String, AssistantFeedback?)>[];
  Future<bool> call(String rowId, AssistantFeedback? f) async {
    calls.add((rowId, f));
    if (throws) throw StateError('transport down');
    return landed;
  }
}

void main() {
  testWidgets('a complete row carries both controls, unlit', (t) async {
    _phone(t);
    await t.pumpWidget(_app(_fixture(), host: SessionPaneHost(onAssistantFeedback: _Sink().call)));
    expect(find.byTooltip('Like'), findsOneWidget);
    expect(find.byTooltip('Dislike'), findsOneWidget);
    expect(find.byIcon(Icons.thumb_up), findsNothing);
    expect(find.byIcon(Icons.thumb_down), findsNothing);
    expect(find.byIcon(Icons.thumb_up_outlined), findsOneWidget);
    expect(find.byIcon(Icons.thumb_down_outlined), findsOneWidget);
  });

  testWidgets('tap like dispatches like and lights up', (t) async {
    _phone(t);
    final sink = _Sink();
    await t.pumpWidget(_app(_fixture(), host: SessionPaneHost(onAssistantFeedback: sink.call)));
    await t.tap(find.byTooltip('Like'));
    await t.pumpAndSettle();
    expect(sink.calls, [('a1', AssistantFeedback.like)]);
    expect(find.byTooltip('Liked'), findsOneWidget);
    expect(find.byIcon(Icons.thumb_up), findsOneWidget);
  });

  testWidgets('re-tapping the lit one sends null in one dispatch', (t) async {
    _phone(t);
    final sink = _Sink();
    await t.pumpWidget(_app(_fixture(feedback: AssistantFeedback.like),
        host: SessionPaneHost(onAssistantFeedback: sink.call)));
    expect(find.byTooltip('Liked'), findsOneWidget);
    await t.tap(find.byTooltip('Liked'));
    await t.pumpAndSettle();
    expect(sink.calls, [('a1', null)]);
    expect(find.byTooltip('Like'), findsOneWidget);
    expect(find.byIcon(Icons.thumb_up), findsNothing);
  });

  testWidgets('like to dislike is one dispatch, not two', (t) async {
    _phone(t);
    final sink = _Sink();
    await t.pumpWidget(_app(_fixture(feedback: AssistantFeedback.like),
        host: SessionPaneHost(onAssistantFeedback: sink.call)));
    await t.tap(find.byTooltip('Dislike'));
    await t.pumpAndSettle();
    expect(sink.calls, [('a1', AssistantFeedback.dislike)]);
    expect(find.byTooltip('Disliked'), findsOneWidget);
    expect(find.byTooltip('Like'), findsOneWidget);
  });

  testWidgets('a dispatch that returns false puts the pair back', (t) async {
    _phone(t);
    final sink = _Sink(landed: false);
    await t.pumpWidget(_app(_fixture(), host: SessionPaneHost(onAssistantFeedback: sink.call)));
    await t.tap(find.byTooltip('Like'));
    await t.pumpAndSettle();
    expect(sink.calls, [('a1', AssistantFeedback.like)]);
    expect(find.byTooltip('Like'), findsOneWidget);
    expect(find.byIcon(Icons.thumb_up), findsNothing);
  });

  testWidgets('a dispatch that throws puts the pair back', (t) async {
    _phone(t);
    final sink = _Sink(throws: true);
    await t.pumpWidget(_app(_fixture(), host: SessionPaneHost(onAssistantFeedback: sink.call)));
    await t.tap(find.byTooltip('Dislike'));
    await t.pumpAndSettle();
    expect(sink.calls, [('a1', AssistantFeedback.dislike)]);
    expect(find.byTooltip('Dislike'), findsOneWidget);
    expect(find.byIcon(Icons.thumb_down), findsNothing);
  });

  testWidgets('the row seeds the lit state without a tap', (t) async {
    _phone(t);
    final sink = _Sink();
    await t.pumpWidget(_app(_fixture(feedback: AssistantFeedback.dislike),
        host: SessionPaneHost(onAssistantFeedback: sink.call)));
    expect(find.byTooltip('Disliked'), findsOneWidget);
    expect(find.byIcon(Icons.thumb_down), findsOneWidget);
    expect(sink.calls, isEmpty);
  });

  testWidgets('an interrupted row carries no pair', (t) async {
    _phone(t);
    await t.pumpWidget(_app(_fixture(state: AssistantTextState.interrupted),
        host: SessionPaneHost(onAssistantFeedback: _Sink().call)));
    expect(find.byTooltip('Like'), findsNothing);
    expect(find.byTooltip('Dislike'), findsNothing);
  });

  testWidgets('a streaming row carries no pair', (t) async {
    _phone(t);
    await t.pumpWidget(_app(_fixture(state: AssistantTextState.streaming),
        host: SessionPaneHost(onAssistantFeedback: _Sink().call)));
    expect(find.byTooltip('Like'), findsNothing);
  });

  testWidgets('no host callback, no pair', (t) async {
    _phone(t);
    await t.pumpWidget(_app(_fixture()));
    expect(find.byTooltip('Like'), findsNothing);
    expect(find.byTooltip('Dislike'), findsNothing);
  });

  testWidgets('Arabic labels come from the shipped catalog', (t) async {
    _phone(t);
    final sink = _Sink();
    await t.pumpWidget(_app(_fixture(), rtl: true,
        host: SessionPaneHost(onAssistantFeedback: sink.call)));
    expect(find.byTooltip('إعجاب'), findsOneWidget);
    expect(find.byTooltip('عدم إعجاب'), findsOneWidget);
    await t.tap(find.byTooltip('إعجاب'));
    await t.pumpAndSettle();
    expect(find.byTooltip('أعجبني'), findsOneWidget);
    expect(sink.calls, [('a1', AssistantFeedback.like)]);
  });

  test('an unrated row carries no feedback key at all', () {
    // The engine omits the key rather than writing an explicit null, so
    // absence has to read as unrated.
    final wire = <String, Object?>{'kind': 'assistantText', 'text': 'answer'};
    expect(wire.containsKey('feedback'), isFalse);
    expect(wire['feedback'], isNull);
    expect(AssistantFeedback.parse(wire['feedback']), isNull);
  });

  test('only like and dislike survive the parse', () {
    expect(AssistantFeedback.parse('like'), AssistantFeedback.like);
    expect(AssistantFeedback.parse('dislike'), AssistantFeedback.dislike);
    expect(AssistantFeedback.parse('meh'), isNull);
    expect(AssistantFeedback.parse(null), isNull);
    expect(AssistantFeedback.like.wire, 'like');
  });

  test('a rating change makes the row unequal, so it repaints', () {
    const plain = AssistantTextRow('a1', markdown: 'm', timeLabel: 't');
    const rated = AssistantTextRow('a1',
        markdown: 'm', timeLabel: 't', feedback: AssistantFeedback.like);
    expect(plain == rated, isFalse);
  });

}
