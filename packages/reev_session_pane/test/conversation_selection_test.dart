// Row 57 slice 1: quoting a passage from the transcript.
//
// The caps, the guard and the prompt block are the reference's
// (packages/ui/src/lib/conversationSelectionGuard.ts:25-47,
// packages/shared/src/conversationSelection.ts:2-36 @ REEV archive 2026-12-01
// (copy c7735821, 26,141 files)); the widget tests pin what the reader gets.
import 'package:flutter/gestures.dart'
    show PointerDeviceKind, kSecondaryMouseButton;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

Widget _app(List<ConversationRow> rows, {TimelineSelectionActions? actions}) =>
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      home: Scaffold(
        body: TimelineView(rows: rows, selectionActions: actions),
      ),
    );

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
  t.view.devicePixelRatio = 2.75;
  addTearDown(t.view.reset);
}

void main() {
  group('guard', () {
    ConversationSelectionGuardResult run({
      bool enabled = true,
      bool sameRow = true,
      bool insideTimeline = true,
      bool excludedEndpoint = false,
      bool sameSelectableRegion = true,
      bool supportedContent = true,
      String text = 'a passage',
      bool hasLayout = true,
    }) =>
        conversationSelectionGuard(
          enabled: enabled,
          sameRow: sameRow,
          insideTimeline: insideTimeline,
          excludedEndpoint: excludedEndpoint,
          sameSelectableRegion: sameSelectableRegion,
          supportedContent: supportedContent,
          text: text,
          hasLayout: hasLayout,
        );

    test('offers the action for a passage inside one supported row', () {
      expect(run(), ConversationSelectionGuardResult.eligible);
    });

    test('refuses a selection that spans rows', () {
      expect(run(sameRow: false), ConversationSelectionGuardResult.ineligible);
    });

    test('refuses a selection whose end lands inside a control', () {
      expect(
        run(excludedEndpoint: true),
        ConversationSelectionGuardResult.ineligible,
      );
    });

    test('refuses when the host turned the action off', () {
      expect(run(enabled: false), ConversationSelectionGuardResult.ineligible);
    });

    test('refuses a selection outside the timeline', () {
      expect(
        run(insideTimeline: false),
        ConversationSelectionGuardResult.ineligible,
      );
    });

    test('refuses a selection across two selectable regions', () {
      expect(
        run(sameSelectableRegion: false),
        ConversationSelectionGuardResult.ineligible,
      );
    });

    test('refuses a row the reference does not quote from', () {
      expect(
        run(supportedContent: false),
        ConversationSelectionGuardResult.ineligible,
      );
    });

    test('refuses empty text and a selection with no layout', () {
      expect(run(text: ''), ConversationSelectionGuardResult.ineligible);
      expect(run(hasLayout: false), ConversationSelectionGuardResult.ineligible);
      // The guard only refuses empty text; the widget trims before asking, so a
      // whitespace-only selection never reaches it as text.
      expect(run(text: '   '), ConversationSelectionGuardResult.eligible);
    });

    test('a passage of exactly the cap is quoted, one character more is not', () {
      expect(
        run(text: 'x' * kConversationSelectionMaxTextLength),
        ConversationSelectionGuardResult.eligible,
      );
      expect(
        run(text: 'x' * (kConversationSelectionMaxTextLength + 1)),
        ConversationSelectionGuardResult.singleLimit,
      );
    });
  });

  group('prompt block', () {
    test('no selections leaves the draft untouched', () {
      expect(buildPromptWithConversationSelections('hello', const []), 'hello');
    });

    test('a passage is appended as the reference fenced block', () {
      expect(
        buildPromptWithConversationSelections(
          'why?',
          const [ConversationSelectionText(text: 'the answer')],
        ),
        'why?\n\n# userselect:\n```userselect\n'
        '[{"text":"the answer"}]\n```',
      );
    });

    test('a file selection carries its path and nothing else', () {
      expect(
        buildPromptWithConversationSelections(
          '',
          const [ConversationSelectionText(text: 'lines', path: 'lib/a.dart')],
        ),
        '# userselect:\n```userselect\n'
        '[{"path":"lib/a.dart","text":"lines"}]\n```',
      );
    });

    test('a blank path is not written', () {
      expect(
        buildPromptWithConversationSelections(
          '',
          const [ConversationSelectionText(text: 'lines', path: '  ')],
        ),
        '# userselect:\n```userselect\n[{"text":"lines"}]\n```',
      );
    });
  });

  group('draft scope', () {
    ConversationSelectionReference ref(String id, String text,
            {String? path}) =>
        ConversationSelectionReference(
          id: id,
          sourceSessionId: 's',
          sourceRowId: 'r$id',
          contentType: ConversationSelectionContentType.assistant,
          text: text,
          path: path,
        );

    test('the same passage is not added twice', () {
      final scope = ConversationSelectionScope();
      expect(scope.add(ref('1', 'same')), ConversationSelectionAppendResult.added);
      expect(
        scope.add(ref('2', 'same')),
        ConversationSelectionAppendResult.duplicate,
      );
      expect(scope.references.length, 1);
    });

    test('the ninth selection is refused', () {
      final scope = ConversationSelectionScope();
      for (var i = 0; i < kConversationSelectionMaxCount; i++) {
        expect(scope.add(ref('$i', 'passage $i')), ConversationSelectionAppendResult.added);
      }
      expect(scope.add(ref('9', 'one more')), ConversationSelectionAppendResult.limitCount);
      expect(scope.references.length, kConversationSelectionMaxCount);
    });

    test('a selection that would pass the total length is refused', () {
      final scope = ConversationSelectionScope();
      final chunk = kConversationSelectionMaxTotalLength ~/ 2;
      expect(scope.add(ref('1', 'x' * chunk)), ConversationSelectionAppendResult.added);
      expect(scope.add(ref('2', 'y' * chunk)), ConversationSelectionAppendResult.added);
      expect(
        scope.add(ref('3', 'y')),
        ConversationSelectionAppendResult.limitTotal,
      );
    });

    test('removing one leaves the rest, and clear empties the draft', () {
      final scope = ConversationSelectionScope();
      scope.add(ref('1', 'one'));
      scope.add(ref('2', 'two'));
      scope.remove('1');
      expect(scope.references.map((r) => r.text), ['two']);
      scope.clear();
      expect(scope.references, isEmpty);
    });
  });

  group('timeline menu', () {
    testWidgets('a passage inside one answer offers Add to chat and reports it',
        (t) async {
      _phone(t);
      final added = <ConversationSelectionReference>[];
      await t.pumpWidget(_app(
        const [
          AssistantTextRow('a1',
              markdown: 'The refresh token was stale in lib/auth.dart.'),
        ],
        actions: TimelineSelectionActions(
          sessionId: 's1',
          onAdd: added.add,
        ),
      ));
      await t.pump(const Duration(milliseconds: 300));

      final rect = t.getRect(find.textContaining('refresh token').first);
      final g = await t.startGesture(
        Offset(rect.left + 2, rect.center.dy),
        kind: PointerDeviceKind.mouse,
      );
      await g.moveTo(Offset(rect.right - 2, rect.center.dy));
      await g.up();
      await t.pumpAndSettle();
      await t.tapAt(rect.center, buttons: kSecondaryMouseButton);
      await t.pumpAndSettle();

      expect(find.byType(ConversationSelectionMenu), findsOneWidget);
      expect(find.text('Add to chat'), findsOneWidget);
      await t.tap(find.text('Add to chat'));
      await t.pumpAndSettle();

      expect(added, hasLength(1));
      expect(added.single.text, contains('refresh token'));
      expect(added.single.sourceRowId, 'a1');
      expect(added.single.sourceSessionId, 's1');
      expect(added.single.contentType, ConversationSelectionContentType.assistant);
    });

    testWidgets('a selection the guard refuses keeps the platform menu',
        (t) async {
      _phone(t);
      final added = <ConversationSelectionReference>[];
      await t.pumpWidget(_app(
        const [
          UserInputRow('u1', text: 'first message'),
          AssistantTextRow('a1', markdown: 'second message'),
        ],
        actions: TimelineSelectionActions(sessionId: 's1', onAdd: added.add),
      ));
      await t.pump(const Duration(milliseconds: 300));

      // Select all: the selection starts above the first row (in the list's
      // padding), so it is not a selection inside one row and the guard refuses
      // it. Copy stays reachable through the platform menu.
      final region = t.state<SelectableRegionState>(find.byType(SelectableRegion));
      region.selectAll();
      await t.pump();
      final rect = t.getRect(find.textContaining('second message').first);
      await t.tapAt(rect.center, buttons: kSecondaryMouseButton);
      await t.pumpAndSettle();

      expect(find.text('Add to chat'), findsNothing);
      expect(added, isEmpty);
      expect(find.byType(AdaptiveTextSelectionToolbar), findsOneWidget);
      expect(find.byType(ConversationSelectionMenu), findsNothing);
    });

    testWidgets('a passage over the cap shows the limit line, not the action',
        (t) async {
      _phone(t);
      final added = <ConversationSelectionReference>[];
      final long = 'x' * (kConversationSelectionMaxTextLength + 1);
      await t.pumpWidget(_app(
        [AssistantTextRow('a1', markdown: long)],
        actions: TimelineSelectionActions(sessionId: 's1', onAdd: added.add),
      ));
      await t.pump(const Duration(milliseconds: 300));

      final region = t.state<SelectableRegionState>(find.byType(SelectableRegion));
      region.selectAll();
      await t.pump();
      final rect = t.getRect(find.byType(SelectableRegion));
      await t.tapAt(rect.center, buttons: kSecondaryMouseButton);
      await t.pumpAndSettle();

      expect(find.byKey(const Key('selection-limit')), findsOneWidget);
      expect(find.text('Add to chat'), findsNothing);
      expect(added, isEmpty);
    });

    testWidgets('with no host action the platform menu is unchanged', (t) async {
      _phone(t);
      await t.pumpWidget(_app(const [
        AssistantTextRow('a1', markdown: 'some answer'),
      ]));
      await t.pump(const Duration(milliseconds: 300));

      final region = t.state<SelectableRegionState>(find.byType(SelectableRegion));
      region.selectAll();
      await t.pump();
      final rect = t.getRect(find.byType(SelectableRegion));
      await t.tapAt(rect.center, buttons: kSecondaryMouseButton);
      await t.pumpAndSettle();

      expect(find.text('Add to chat'), findsNothing);
      expect(find.byType(AdaptiveTextSelectionToolbar), findsOneWidget);
    });
  });
}
