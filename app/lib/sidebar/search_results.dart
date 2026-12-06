import 'package:material_ui/material_ui.dart';

import 'search_backend.dart';

/// One in-memory title match: a session the sidebar already knows, matched on
/// its title or project name. These keep working when the index cannot answer,
/// which is the honest fallback on a phone whose index is not fed yet.
class SearchLocalRow {
  const SearchLocalRow({
    required this.sessionId,
    required this.title,
    this.project,
    this.time,
  });

  final String sessionId;
  final String title;
  final String? project;
  final String? time;
}

/// One session row in the sheet: either a title hit from the index, or an
/// in-memory title match. [fromIndex] says which.
class SearchSessionRow {
  const SearchSessionRow({
    required this.sessionId,
    required this.title,
    required this.fromIndex,
    this.project,
    this.time,
  });

  final String sessionId;
  final String title;
  final bool fromIndex;
  final String? project;
  final String? time;
}

/// Everything the sheet renders for a non-empty query.
class SearchResultsView {
  const SearchResultsView({
    required this.sessions,
    required this.messages,
    required this.degraded,
    required this.partial,
    required this.behind,
    required this.behindFailed,
  });

  final List<SearchSessionRow> sessions;
  final List<MessageHit> messages;

  /// The index served the newest matches instead of the ranked ones.
  final bool degraded;

  /// One of the two calls failed, so this list is incomplete.
  final bool partial;

  /// The index is behind the session store, so a missing match may not have been indexed yet.
  final bool behind;

  /// The last feed pass failed: the index is not catching up, it stopped.
  final bool behindFailed;

  bool get isEmpty => sessions.isEmpty && messages.isEmpty;
}

/// Merges the index's title hits with the in-memory matches.
///
/// Index hits come first (the backend's relevance order) and win a duplicate
/// session id: the in-memory copy only adds the project label and time, which
/// the caller can look up by id. Message hits are kept as they are: two hits in
/// one session are two different messages.
SearchResultsView mergeSearchResults({
  required List<SessionHit> indexSessions,
  required List<MessageHit> messages,
  required List<SearchLocalRow> local,
  required bool degraded,
  required bool partial,
  required bool behind,
  required bool behindFailed,
}) {
  final seen = <String>{};
  final sessions = <SearchSessionRow>[];
  for (final hit in indexSessions) {
    if (!seen.add(hit.sessionId)) continue;
    sessions.add(SearchSessionRow(
      sessionId: hit.sessionId,
      title: hit.title,
      fromIndex: true,
    ));
  }
  for (final row in local) {
    if (!seen.add(row.sessionId)) continue;
    sessions.add(SearchSessionRow(
      sessionId: row.sessionId,
      title: row.title,
      fromIndex: false,
      project: row.project,
      time: row.time,
    ));
  }
  return SearchResultsView(
    sessions: sessions,
    messages: <MessageHit>[
      for (final m in messages)
        if (m.snippet.isNotEmpty) m,
    ],
    degraded: degraded,
    partial: partial,
    behind: behind,
    behindFailed: behindFailed,
  );
}

/// The per-term evidence of one hit as short labels ("payment ×3").
///
/// A term with no occurrence in the message is dropped: the index matched the
/// row, but this word is not in its text, and a label a reader cannot find is
/// noise. Every label kept is verifiable in the snippet or the conversation.
List<String> evidenceParts(HitExplain e) => <String>[
      for (final t in e.terms)
        if (t.count > 0) '${t.term} ×${t.count}',
    ];

/// Clamps, drops and merges highlight ranges so they can be sliced out of
/// [snippet] without throwing. Offsets are UTF-16, like Dart strings.
List<(int, int)> normalizeHighlights(String snippet, List<(int, int)> raw) {
  final length = snippet.length;
  final clamped = <(int, int)>[];
  for (final (start, end) in raw) {
    final a = start < 0 ? 0 : start;
    final b = end > length ? length : end;
    if (a >= length || b <= a) continue;
    clamped.add((a, b));
  }
  clamped.sort((x, y) => x.$1.compareTo(y.$1));
  final merged = <(int, int)>[];
  for (final (a, b) in clamped) {
    if (merged.isNotEmpty && a <= merged.last.$2) {
      final last = merged.removeLast();
      merged.add((last.$1, b > last.$2 ? b : last.$2));
    } else {
      merged.add((a, b));
    }
  }
  return merged;
}

/// Splits [snippet] into styled spans with the matched ranges in [mark].
/// Concatenating the span texts gives back [snippet] exactly.
List<TextSpan> snippetSpans({
  required String snippet,
  required List<(int, int)> highlights,
  required TextStyle base,
  required TextStyle mark,
}) {
  final ranges = normalizeHighlights(snippet, highlights);
  if (ranges.isEmpty) return <TextSpan>[TextSpan(text: snippet, style: base)];
  final out = <TextSpan>[];
  var at = 0;
  for (final (start, end) in ranges) {
    if (start > at) out.add(TextSpan(text: snippet.substring(at, start), style: base));
    out.add(TextSpan(text: snippet.substring(start, end), style: mark));
    at = end;
  }
  if (at < snippet.length) out.add(TextSpan(text: snippet.substring(at), style: base));
  return out;
}
