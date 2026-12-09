import 'dart:convert' show jsonEncode;

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'flow.dart' show ComposerKey;

/// One passage quoted into the draft. The composer only carries what the
/// prompt block needs plus an id for removal; where the passage came from stays
/// with the surface that produced it, because the block deliberately carries no
/// sender identity
/// (`buildPromptWithConversationSelections`, packages/shared/src/conversationSelection.ts:24-36
/// @ REEV archive 2026-12-01 (copy c7735821, 26,141 files)).
@immutable
class ComposerQuote {
  const ComposerQuote({required this.id, required this.text, this.path});

  final String id;
  final String text;

  /// Set when the selection came from a file rather than the transcript.
  final String? path;

  Map<String, Object?> toPromptJson() {
    final p = path?.trim() ?? '';
    return p.isEmpty ? {'text': text} : {'path': path, 'text': text};
  }

  bool samePassage(ComposerQuote other) =>
      other.text == text && other.path == path;
}

/// The passages waiting on one draft. Caps are enforced where a passage is
/// added (see the session pane's selection scope); this holds what it is given.
final composerQuotesProvider = NotifierProvider.autoDispose
    .family<ComposerQuotes, List<ComposerQuote>, ComposerKey>(ComposerQuotes.new);

class ComposerQuotes
    extends AutoDisposeFamilyNotifier<List<ComposerQuote>, ComposerKey> {
  @override
  List<ComposerQuote> build(ComposerKey arg) => const [];

  void add(ComposerQuote quote) {
    final next = withQuote(state, quote);
    if (!identical(next, state)) state = next;
  }

  void remove(String id) {
    final next = withoutQuote(state, id);
    if (!identical(next, state)) state = next;
  }

  void clear() {
    if (state.isEmpty) return;
    state = const [];
  }
}

/// The text the engine receives: the visible draft with the quoted passages
/// appended as the reference's fenced block. A draft with no quotes is sent
/// exactly as typed.
String composerPromptText(String visibleContent, List<ComposerQuote> quotes) {
  if (quotes.isEmpty) return visibleContent;
  final block = [
    '# userselect:',
    '```userselect',
    jsonEncode([for (final q in quotes) q.toPromptJson()]),
    '```',
  ].join('\n');
  return visibleContent.isEmpty ? block : '$visibleContent\n\n$block';
}

/// Adding the same passage twice is a no-op: the reference refuses a duplicate
/// rather than listing it again. Returns the same list when nothing changed, so
/// callers can skip a notification.
List<ComposerQuote> withQuote(List<ComposerQuote> current, ComposerQuote quote) {
  if (current.any((q) => q.samePassage(quote))) return current;
  return [...current, quote];
}

List<ComposerQuote> withoutQuote(List<ComposerQuote> current, String id) {
  if (!current.any((q) => q.id == id)) return current;
  return [
    for (final q in current)
      if (q.id != id) q,
  ];
}
