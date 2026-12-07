/// The status panel's Plans section: which settled plan tool calls become
/// rows, and what each row is called.
///
/// Ported from the reference:
/// - `getPlanDirectoryTitle` (lib/planToolCall.ts) - the title rule.
/// - `extractPlanToolCallContent` (same file) - the markdown precedence.
/// - `buildSessionPlansModel` (conversationStatusPanelModel.ts:197-224 at
///   v3.18.2, fec9759) - the filter, the order and the markdown gate. The
///   reference at 82a618d4 no longer has that model: the panel reads
///   `PlanState` through `buildPlanModel` there, so this port keeps the
///   v3.18.2 rule.
library;

import 'dart:convert';

/// One row of the Plans section: a plan the session produced, ready to open.
class ReevSessionPlanItem {
  const ReevSessionPlanItem({
    required this.rowId,
    required this.toolCallId,
    required this.markdown,
    this.title,
  });

  /// The wire row id, used only for ordering (newest first).
  final int rowId;

  /// The tool call the plan came from; the open request is keyed on it.
  final String toolCallId;

  /// The plan itself, exactly as the tool call carried it.
  final String markdown;

  /// The derived directory title, or null when the markdown yields none - the
  /// section then shows the "Plan" fallback.
  final String? title;

  @override
  String toString() =>
      'ReevSessionPlanItem($rowId, $toolCallId, $title)';
}

/// The first H1 (`#` but not `##`), else the first non-empty line with its
/// leading decoration (`#..######`, `>`, `-`, `*`, `+`) stripped, else null.
///
/// The negative lookahead matters: "## Summary" is not an H1, so a plan whose
/// first heading is an H2 falls through to the line rule and keeps the `##`.
/// Ported verbatim from the reference regexes.
String? planDirectoryTitle(String markdown) {
  final h1 = _h1.firstMatch(markdown);
  final h1Text = h1?.group(1)?.trim();
  if (h1Text != null && h1Text.isNotEmpty) return h1Text;
  for (final line in markdown.split(RegExp(r'\r?\n'))) {
    final title = line.replaceFirst(_leadingDecoration, '').trim();
    if (title.isNotEmpty) return title;
  }
  return null;
}

/// `/^\s{0,3}#(?!#)\s+(.+?)\s*#*\s*$/m` - `\s` in JS includes `\n`, so the
/// Dart port keeps the same set rather than `[ \t]`.
final RegExp _h1 = RegExp(r'^[\s]{0,3}#(?!#)[\s]+(.+?)[\s]*#*[\s]*$',
    multiLine: true);

/// `/^\s{0,3}(?:#{1,6}\s+|>\s*|[-*+]\s+)/`
final RegExp _leadingDecoration =
    RegExp(r'^[\s]{0,3}(?:#{1,6}[\s]+|>[\s]*|[-*+][\s]+)');

/// Markdown and the plan file it was written to, when the call carried one.
class ReevPlanContent {
  const ReevPlanContent(this.markdown, {this.planFilePath});
  final String markdown;
  final String? planFilePath;
}

/// The plan content of a tool call row, in the reference's precedence order:
/// input, then inputText parsed as JSON, then output, then raw.rawInput /
/// raw.rawOutput, then each entry of raw.content (nested `content` first).
///
/// A bare string in any of those positions is the markdown itself. `inputText`
/// is the streaming preview the bridge fills before the parsed input replaces
/// it (v4_bridge.rs:463-495), so an in-flight row is read from there; it is not
/// required to be complete JSON and a parse failure falls through, as in the
/// reference.
ReevPlanContent? extractPlanContent(Map<String, dynamic> row) {
  final fromInput = _markdownOf(row['input']);
  if (fromInput != null) return fromInput;

  final inputText = row['inputText'];
  if (inputText is String && inputText.trim().isNotEmpty) {
    try {
      final fromText = _markdownOf(jsonDecode(inputText));
      if (fromText != null) return fromText;
    } on FormatException {
      // Streaming input that is not complete JSON yet: fall through.
    }
  }

  final fromOutput = _markdownOf(row['output']);
  if (fromOutput != null) return fromOutput;

  final raw = row['raw'];
  if (raw is Map) {
    for (final candidate in [raw['rawInput'], raw['rawOutput']]) {
      final content = _markdownOf(candidate);
      if (content != null) return content;
    }
    final entries = raw['content'];
    if (entries is List) {
      for (final entry in entries) {
        if (entry is! Map) continue;
        final nested = entry['content'] is Map ? entry['content'] as Map : entry;
        final content = _markdownOf(nested);
        if (content != null) return content;
      }
    }
  }
  return null;
}

ReevPlanContent? _markdownOf(Object? source) {
  if (source is String) {
    final trimmed = source.trim();
    return trimmed.isEmpty ? null : ReevPlanContent(trimmed);
  }
  if (source is! Map) return null;
  String? firstNonEmpty(List<String> keys) {
    for (final key in keys) {
      final value = source[key];
      if (value is String && value.trim().isNotEmpty) return value.trim();
    }
    return null;
  }

  final markdown = firstNonEmpty(const ['plan', 'text', 'content']);
  if (markdown == null) return null;
  return ReevPlanContent(markdown, planFilePath: firstNonEmpty(const ['planFilePath']));
}

/// The section's rows: settled plan tool calls that carry a plan, newest
/// first. Reference: `toolName === "ExitPlanMode"` with status success, error
/// or cancelled, sorted by rowId descending, markdown non-empty.
///
/// The tool name is compared case-insensitively: the wire sends the engine's
/// own casing, and our card layer already lowercases it to route families
/// (identity.dart:82), so an exact match would drop rows on a casing change.
/// Nothing else can collide with `exitplanmode`.
List<ReevSessionPlanItem> sessionPlanItems(Iterable<Map<String, dynamic>> rows) {
  const settled = {'success', 'error', 'cancelled'};
  final out = <ReevSessionPlanItem>[];
  for (final row in rows) {
    if (row['kind'] != 'toolCall') continue;
    final name = '${row['toolName'] ?? row['name'] ?? ''}';
    if (name.toLowerCase() != 'exitplanmode') continue;
    if (!settled.contains('${row['status'] ?? ''}')) continue;
    final content = extractPlanContent(row);
    if (content == null) continue;
    final toolCallId = '${row['toolCallId'] ?? ''}';
    if (toolCallId.isEmpty) continue;
    out.add(ReevSessionPlanItem(
      rowId: row['rowId'] is num ? (row['rowId'] as num).toInt() : 0,
      toolCallId: toolCallId,
      markdown: content.markdown,
      title: planDirectoryTitle(content.markdown),
    ));
  }
  out.sort((a, b) => b.rowId.compareTo(a.rowId));
  return out;
}
