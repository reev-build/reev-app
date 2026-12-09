import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../model/rows.dart';

/// Caps copied from the reference, not chosen here
/// (`packages/shared/src/conversationSelection.ts:2-4` @ REEV archive
/// 2026-12-01 (copy c7735821, 26,141 files)): one selection carries at most
/// 8,000 characters, a draft holds at most 8 selections and 16,000 characters
/// across all of them.
const int kConversationSelectionMaxTextLength = 8000;
const int kConversationSelectionMaxCount = 8;
const int kConversationSelectionMaxTotalLength = 16000;

/// Which part of a turn a selection came from
/// (`ConversationSelectionContentType`, conversationSelectionReference.ts:17).
enum ConversationSelectionContentType { user, assistant, reasoning, tool }

/// A passage the user selected, in the shape the prompt block carries. A
/// selection made in a file carries its path; a selection in the transcript
/// does not (`ConversationSelectionText`, conversationSelection.ts:7-15).
@immutable
class ConversationSelectionText {
  const ConversationSelectionText({required this.text, this.path});

  final String text;
  final String? path;

  /// One entry of the `# userselect:` block. The reference writes the path
  /// first and only when it is non-blank
  /// (conversationSelection.ts:29-31), so the JSON is `{path, text}` or
  /// `{text}` and never carries an empty path.
  Map<String, Object?> toPromptJson() {
    final p = path?.trim() ?? '';
    return p.isEmpty ? {'text': text} : {'path': path, 'text': text};
  }

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ConversationSelectionText &&
          other.text == text &&
          other.path == path;

  @override
  int get hashCode => Object.hash(text, path);
}

/// A selection with the identity of what it came from
/// (`MessageSelectionReference`, conversationSelectionReference.ts:19-24).
@immutable
class ConversationSelectionReference extends ConversationSelectionText {
  const ConversationSelectionReference({
    required this.id,
    required this.sourceSessionId,
    required this.sourceRowId,
    required this.contentType,
    required super.text,
    super.path,
  });

  final String id;
  final String sourceSessionId;
  final String sourceRowId;
  final ConversationSelectionContentType contentType;
}

/// Result of the reference's eligibility test
/// (`ConversationSelectionGuardResult`, conversationSelectionGuard.ts:3).
enum ConversationSelectionGuardResult { eligible, ineligible, singleLimit }

/// The eight conditions the reference tests before it offers the action
/// (`guardConversationSelectionCandidate`, conversationSelectionGuard.ts:25-47).
/// The order is the reference's, so a condition added there lands in the same
/// place here.
///
/// Two of them are structural in a Flutter transcript rather than checked at
/// runtime: rows sit inside one [SelectionArea], so a selection always shares
/// one selectable region, and row content carries no selectable controls, so
/// no selection endpoint can land inside one. They stay parameters so the
/// first selectable control inside a row has somewhere to report itself.
ConversationSelectionGuardResult conversationSelectionGuard({
  required bool enabled,
  required bool sameRow,
  required bool insideTimeline,
  required bool excludedEndpoint,
  required bool sameSelectableRegion,
  required bool supportedContent,
  required String text,
  required bool hasLayout,
}) {
  if (!enabled ||
      !sameRow ||
      !insideTimeline ||
      excludedEndpoint ||
      !sameSelectableRegion ||
      !supportedContent ||
      text.isEmpty ||
      !hasLayout) {
    return ConversationSelectionGuardResult.ineligible;
  }
  return text.length > kConversationSelectionMaxTextLength
      ? ConversationSelectionGuardResult.singleLimit
      : ConversationSelectionGuardResult.eligible;
}

/// Which content type a row contributes, or null for a row the reference does
/// not offer a selection from (`contentTypeForRow`,
/// ConversationSelectionTooltip.tsx:26-32 @ REEV archive 2026-12-01 (copy
/// c7735821, 26,141 files)): only user input, assistant text, reasoning and
/// tool calls.
ConversationSelectionContentType? selectionContentTypeFor(ConversationRow row) {
  return switch (row) {
    UserInputRow() => ConversationSelectionContentType.user,
    AssistantTextRow() => ConversationSelectionContentType.assistant,
    ReasoningRow() => ConversationSelectionContentType.reasoning,
    ToolCallRow() => ConversationSelectionContentType.tool,
    _ => null,
  };
}

/// What the draft did with an added selection
/// (`ConversationSelectionAppendResult`, conversationSelectionReference.ts:53-60).
enum ConversationSelectionAppendResult {
  added,
  duplicate,
  limitCount,
  limitTotal,
}

/// The selections waiting on one draft, with the reference's caps: a repeated
/// passage is not added twice, and count and total length are enforced when the
/// selection is added rather than when the message is sent.
class ConversationSelectionScope extends ChangeNotifier {
  final List<ConversationSelectionReference> _references = [];

  List<ConversationSelectionReference> get references =>
      List.unmodifiable(_references);

  bool get isEmpty => _references.isEmpty;

  int get totalLength =>
      _references.fold(0, (sum, r) => sum + r.text.length);

  ConversationSelectionAppendResult add(ConversationSelectionReference r) {
    final duplicate = _references.any((e) => e.text == r.text && e.path == r.path);
    if (duplicate) return ConversationSelectionAppendResult.duplicate;
    if (_references.length >= kConversationSelectionMaxCount) {
      return ConversationSelectionAppendResult.limitCount;
    }
    if (totalLength + r.text.length > kConversationSelectionMaxTotalLength) {
      return ConversationSelectionAppendResult.limitTotal;
    }
    _references.add(r);
    notifyListeners();
    return ConversationSelectionAppendResult.added;
  }

  void remove(String id) {
    final before = _references.length;
    _references.removeWhere((r) => r.id == id);
    if (_references.length != before) notifyListeners();
  }

  void clear() {
    if (_references.isEmpty) return;
    _references.clear();
    notifyListeners();
  }

  /// The text the engine receives: the visible draft with the selections
  /// appended as a fenced block
  /// (`buildPromptWithConversationSelections`, conversationSelection.ts:24-36).
  String buildPrompt(String visibleContent) =>
      buildPromptWithConversationSelections(visibleContent, _references);
}

/// Appends the reference's `# userselect:` block to the draft text. Sender
/// identity is deliberately not sent: only the passage, and the path when the
/// selection came from a file.
String buildPromptWithConversationSelections(
  String visibleContent,
  List<ConversationSelectionText> references,
) {
  if (references.isEmpty) return visibleContent;
  final block = [
    '# userselect:',
    '```userselect',
    jsonEncode([for (final r in references) r.toPromptJson()]),
    '```',
  ].join('\n');
  return visibleContent.isEmpty ? block : '$visibleContent\n\n$block';
}

/// Ids only need to be unique inside one draft; the reference mints a uuid and
/// nothing reads the value back.
String newConversationSelectionId([int? seed]) {
  _selectionIdSeq += 1;
  return 'sel-${seed ?? DateTime.now().microsecondsSinceEpoch}-$_selectionIdSeq';
}

int _selectionIdSeq = 0;
