import 'dart:async';
import 'dart:ui' show Color;

import 'package:flutter/foundation.dart';

import 'search_backend.dart';

/// One conversation row a match was paired with, and the ranges to mark in it.
class FindMark {
  const FindMark({required this.rowId, required this.ranges});

  final String rowId;

  /// UTF-16 ranges into the row's own text.
  final List<(int, int)> ranges;
}

/// Pairs index matches with conversation rows by text.
///
/// The index reports UTF-16 offsets into the message text, and a row carries
/// that text verbatim, so the pair is an exact test: the substring at
/// `[match.start, match.end)` must equal the query. Nothing here is fuzzy.
///
/// Two cases deliberately produce no mark rather than a guess:
///  - the query and the message differ by a fold (typing `مدرسه` for a message
///    that says `مدرسة`), because the offsets no longer point at the typed
///    text;
///  - the message's text is not contained in a single row (a multi-part
///    message), or two rows carry the same text at the same offsets.
///
/// The caller renders those rows with the whole-row mark and says the text was
/// found but not highlighted in place. A missing mark is recoverable; a mark on
/// the wrong row is not.
Map<String, List<(int, int)>> pairMatchesToRows({
  required List<FindMatch> matches,
  required Map<String, String> textByRowId,
  required String query,
}) {
  final needle = query.trim().toLowerCase();
  if (needle.isEmpty || matches.isEmpty || textByRowId.isEmpty) {
    return const <String, List<(int, int)>>{};
  }
  final out = <String, List<(int, int)>>{};
  for (final m in matches) {
    if (m.start < 0 || m.end <= m.start) continue;
    String? rowId;
    var ambiguous = false;
    for (final e in textByRowId.entries) {
      final t = e.value;
      if (m.end > t.length) continue;
      if (t.substring(m.start, m.end).toLowerCase() != needle) continue;
      if (rowId != null) {
        ambiguous = true;
        break;
      }
      rowId = e.key;
    }
    if (rowId == null || ambiguous) continue;
    (out[rowId] ??= <(int, int)>[]).add((m.start, m.end));
  }
  return out;
}

/// What the find bar is doing right now.
enum ConversationFindPhase { idle, searching, results, failed }

/// Find inside one open conversation.
///
/// One request per query: the channel takes a `max` and answers with a
/// `truncated` flag, so there is no cursor and no paging here. [next] and
/// [previous] walk the matches in the order the index returned them, which is
/// message order, and wrap at both ends.
///
/// A late answer for an older query is dropped by generation, the same way
/// [TaskSearchController] does it.
class ConversationFindController extends ChangeNotifier {
  ConversationFindController({
    required SearchBackend? Function() backend,
    required this.sessionId,
    this.debounce = const Duration(milliseconds: 200),
    Timer Function(Duration, void Function())? timerFactory,
  })  : _backendOf = backend,
        _newTimer = timerFactory ?? Timer.new;

  final SearchBackend? Function() _backendOf;
  final String sessionId;
  final Duration debounce;
  final Timer Function(Duration, void Function()) _newTimer;

  ConversationFindPhase _phase = ConversationFindPhase.idle;
  String _query = '';
  List<FindMatch> _matches = const <FindMatch>[];
  int _active = -1;
  bool _truncated = false;
  int _generation = 0;
  Timer? _timer;
  bool _disposed = false;

  ConversationFindPhase get phase => _phase;
  String get query => _query;
  List<FindMatch> get matches => _matches;

  /// Index into [matches] of the match being shown, or -1 when there is none.
  int get activeIndex => _active;
  bool get truncated => _truncated;
  bool get searching => _phase == ConversationFindPhase.searching;
  bool get failed => _phase == ConversationFindPhase.failed;

  /// The query was answered and nothing matched. Never true while searching or
  /// after a failure: those are different states with different text.
  bool get noResults => _phase == ConversationFindPhase.results && _matches.isEmpty;

  FindMatch? get activeMatch =>
      _active >= 0 && _active < _matches.length ? _matches[_active] : null;

  /// Called on every keystroke in the find field.
  void updateQuery(String raw) {
    final next = raw.trim();
    if (next == _query) return;
    _query = next;
    _timer?.cancel();
    _timer = null;
    _generation++;
    if (next.isEmpty) {
      _matches = const <FindMatch>[];
      _active = -1;
      _truncated = false;
      _phase = ConversationFindPhase.idle;
      _notify();
      return;
    }
    _phase = ConversationFindPhase.searching;
    _notify();
    _timer = _newTimer(debounce, () {
      unawaited(_run(next));
    });
  }

  /// Next match, wrapping to the first.
  void next() {
    if (_matches.isEmpty) return;
    _active = (_active + 1) % _matches.length;
    _notify();
  }

  /// Previous match, wrapping to the last.
  void previous() {
    if (_matches.isEmpty) return;
    _active = _active <= 0 ? _matches.length - 1 : _active - 1;
    _notify();
  }

  /// Clears the query and the results; the bar closes on top of this.
  void clear() {
    _timer?.cancel();
    _timer = null;
    _generation++;
    _query = '';
    _matches = const <FindMatch>[];
    _active = -1;
    _truncated = false;
    _phase = ConversationFindPhase.idle;
    _notify();
  }

  Future<void> _run(String query) async {
    final backend = _backendOf();
    if (backend == null) {
      _phase = ConversationFindPhase.failed;
      _notify();
      return;
    }
    final generation = _generation;
    SessionFindResult result;
    try {
      result = await backend.findInSession(sessionId, query);
    } catch (_) {
      if (_stale(generation)) return;
      _phase = ConversationFindPhase.failed;
      _matches = const <FindMatch>[];
      _active = -1;
      _notify();
      return;
    }
    if (_stale(generation)) return;
    _matches = result.matches;
    _truncated = result.truncated;
    _active = result.matches.isEmpty ? -1 : 0;
    _phase = ConversationFindPhase.results;
    _notify();
  }

  bool _stale(int generation) => _disposed || generation != _generation;

  void _notify() {
    if (_disposed) return;
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _timer?.cancel();
    _timer = null;
    super.dispose();
  }
}

/// The tint behind a row that carries a match: stronger for the match being
/// shown, so "next" is visible without reading the counter. Null when the row
/// carries no mark, which is also the answer when pairing refused to mark it.
Color? findRowTint({
  required Map<String, List<(int, int)>> marks,
  required String? activeRowId,
  required String rowId,
  required Color brand,
}) {
  if (!marks.containsKey(rowId)) return null;
  return rowId == activeRowId
      ? brand.withValues(alpha: 0.16)
      : brand.withValues(alpha: 0.06);
}
