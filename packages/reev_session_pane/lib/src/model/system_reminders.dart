// Engine-injected `<system-reminder>…</system-reminder>` blocks are protocol
// plumbing, not conversation. The engine appends them to the prompt it sends
// and they come back in the transcript (restore replays the stored rows, so
// they reappear on every reopen). They are hidden at render time, here, so
// both the app and any other pane host get the same transcript.
import 'rows.dart';

/// A complete block. Non-greedy so several blocks in one message each go.
final RegExp _block = RegExp(
  r'<system-reminder>[\s\S]*?</system-reminder>',
  caseSensitive: false,
);

/// An opening tag with no closing tag: the rest of the message is the block,
/// so it goes too. A half-drawn reminder must never reach the screen.
final RegExp _unterminated = RegExp(
  r'<system-reminder>[\s\S]*$',
  caseSensitive: false,
);

/// Stray tags left by a malformed block (`</system-reminder>` alone).
final RegExp _strayTag = RegExp(r'</?system-reminder>', caseSensitive: false);

/// Blank-line runs the removal leaves behind.
final RegExp _blankRun = RegExp(r'\n[ \t]*\n(?:[ \t]*\n)+');

const String _tag = 'system-reminder';

/// [text] without any system-reminder block, trimmed. Empty means the message
/// was nothing but the block and has nothing left to render.
String stripSystemReminders(String text) {
  if (!text.toLowerCase().contains(_tag)) return text;
  var out = text.replaceAll(_block, '');
  out = out.replaceAll(_unterminated, '');
  out = out.replaceAll(_strayTag, '');
  out = out.replaceAll(_blankRun, '\n\n');
  return out.trim();
}

/// Rows ready to render: text rows lose their system-reminder blocks, and a
/// text row that was only a block disappears instead of leaving an empty
/// bubble. Rows without a reminder are passed through untouched, and a row
/// list with no reminder anywhere is returned as the same list.
List<ConversationRow> sanitizeRows(List<ConversationRow> rows) {
  var clean = true;
  for (final r in rows) {
    final text = switch (r) {
      UserInputRow() => r.text,
      AssistantTextRow() => r.markdown,
      QueuedInputRow() => r.text,
      _ => null,
    };
    if (text != null && text.toLowerCase().contains(_tag)) {
      clean = false;
      break;
    }
  }
  if (clean) return rows;

  final out = <ConversationRow>[];
  for (final r in rows) {
    switch (r) {
      case UserInputRow():
        final t = stripSystemReminders(r.text);
        if (t.isEmpty) continue;
        out.add(t == r.text
            ? r
            : UserInputRow(r.id, text: t, status: r.status, origin: r.origin));
      case AssistantTextRow():
        final t = stripSystemReminders(r.markdown);
        if (t.isEmpty) continue;
        out.add(t == r.markdown
            ? r
            : AssistantTextRow(r.id,
                markdown: t,
                state: r.state,
                timeLabel: r.timeLabel,
                hideActions: r.hideActions));
      case QueuedInputRow():
        final t = stripSystemReminders(r.text);
        if (t.isEmpty) continue;
        out.add(t == r.text ? r : QueuedInputRow(r.id, text: t));
      default:
        out.add(r);
    }
  }
  return out;
}
