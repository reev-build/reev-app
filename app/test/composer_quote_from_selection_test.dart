// Row 57 wiring: the passage a selection carries is exactly what the draft
// holds, and nothing else.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/screens/session_screen.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  test('a transcript selection becomes a draft quote with its passage', () {
    final quote = composerQuoteFromSelection(const ConversationSelectionReference(
      id: 'sel-1',
      sourceSessionId: 's1',
      sourceRowId: 'a1',
      contentType: ConversationSelectionContentType.assistant,
      text: 'the refresh token was stale',
    ));
    expect(quote.id, 'sel-1');
    expect(quote.text, 'the refresh token was stale');
    expect(quote.path, isNull);
    // The block carries the passage and a path when there is one: the session
    // and row the selection came from stay in the UI.
    expect(quote.toPromptJson(), {'text': 'the refresh token was stale'});
  });

  test('a file selection keeps its path', () {
    final quote = composerQuoteFromSelection(const ConversationSelectionReference(
      id: 'sel-2',
      sourceSessionId: 's1',
      sourceRowId: 't1',
      contentType: ConversationSelectionContentType.tool,
      text: 'lines 4-9',
      path: 'lib/auth.dart',
    ));
    expect(quote.toPromptJson(), {'path': 'lib/auth.dart', 'text': 'lines 4-9'});
  });

  testWidgets('a selection reaches the draft the composer sends from',
      (t) async {
    const key = ComposerKey(
        WorkspaceKey('/w'), ComposerScope('ns', 'host', 'p'), 's1');
    late WidgetRef captured;
    var latest = const <ComposerQuote>[];
    await t.pumpWidget(ProviderScope(
      child: MaterialApp(
        home: Consumer(builder: (context, ref, _) {
          captured = ref;
          // Watching keeps the autoDispose draft alive across the add, which is
          // what the composer does.
          latest = ref.watch(composerQuotesProvider(key));
          return const SizedBox.shrink();
        }),
      ),
    ));

    addSelectionQuoteToDraft(
      captured,
      key,
      const ConversationSelectionReference(
        id: 'sel-9',
        sourceSessionId: 's1',
        sourceRowId: 'a1',
        contentType: ConversationSelectionContentType.assistant,
        text: 'the refresh token was stale',
      ),
    );
    await t.pump();

    expect(latest, hasLength(1));
    expect(latest.single.text, 'the refresh token was stale');
    expect(latest.single.id, 'sel-9');
  });
}
