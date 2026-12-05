import 'dart:async';

import 'package:flutter/foundation.dart';

import 'search_backend.dart';

/// What the sheet is showing right now.
///
/// [idle] is the empty query (recent sessions, nothing asked yet); it is never
/// "no results". [unavailable] is its own state: the search service could not
/// answer, which is not the same as "nothing matched".
enum SearchPhase { idle, loading, results, unavailable }

/// Debounce + cancel + fan-out for the task search sheet.
///
/// Typing is cheap and the hub call is not: [updateQuery] restarts a
/// [debounce] timer on every keystroke, and every change bumps a generation
/// counter. A call that lands after the generation moved on is dropped instead
/// of overwriting newer results, which is what "cancel the in-flight query"
/// means here: the transport has no per-call cancel, so the answer is
/// discarded and never rendered. Nothing runs on the UI thread beyond parsing
/// at most 20 hits per group.
class TaskSearchController extends ChangeNotifier {
  TaskSearchController({
    required SearchBackend? Function() backend,
    this.debounce = const Duration(milliseconds: 250),
    Timer Function(Duration, void Function())? timerFactory,
  })  : _backendOf = backend,
        _newTimer = timerFactory ?? Timer.new;

  final SearchBackend? Function() _backendOf;
  final Duration debounce;
  final Timer Function(Duration, void Function()) _newTimer;

  SearchPhase _phase = SearchPhase.idle;
  SearchUnavailableReason? _unavailable;
  String _query = '';
  List<SessionHit> _sessions = const <SessionHit>[];
  MessageSearchResult? _messages;
  bool _partial = false;
  int _generation = 0;
  Timer? _timer;
  bool _disposed = false;

  // The index is asked once per sheet: a status that says "nothing indexed"
  // keeps the sheet on the in-memory title path instead of claiming every
  // query has no results.
  bool _statusChecked = false;
  bool _indexEmpty = false;

  SearchPhase get phase => _phase;
  SearchUnavailableReason? get unavailableReason => _unavailable;
  String get query => _query;
  List<SessionHit> get sessions => _sessions;
  List<MessageHit> get messages => _messages?.hits ?? const <MessageHit>[];
  bool get degraded => _messages?.degraded ?? false;
  bool get partial => _partial;

  /// True once the index is known to have nothing in it. The sheet uses this
  /// to say so plainly instead of showing an empty result list.
  bool get indexEmpty => _indexEmpty;

  /// Called on every keystroke.
  void updateQuery(String raw) {
    final next = raw.trim();
    if (next == _query) return;
    _query = next;
    _timer?.cancel();
    _timer = null;
    _generation++; // anything in flight is now stale
    if (next.isEmpty) {
      _reset();
      _notify();
      return;
    }
    final backend = _backendOf();
    if (backend == null) {
      _fail(SearchUnavailableReason.noTransport);
      return;
    }
    _phase = SearchPhase.loading;
    _notify();
    _timer = _newTimer(debounce, () {
      unawaited(_run(backend, next));
    });
  }

  /// Explicit retry: skips the debounce and re-checks the index status.
  void retry() {
    _timer?.cancel();
    _timer = null;
    _generation++;
    _statusChecked = false;
    _indexEmpty = false;
    _unavailable = null;
    if (_query.isEmpty) {
      _reset();
      _notify();
      return;
    }
    final backend = _backendOf();
    if (backend == null) {
      _fail(SearchUnavailableReason.noTransport);
      return;
    }
    _phase = SearchPhase.loading;
    _notify();
    unawaited(_run(backend, _query));
  }

  @override
  void dispose() {
    _disposed = true;
    _timer?.cancel();
    _timer = null;
    super.dispose();
  }

  Future<void> _run(SearchBackend backend, String query) async {
    final generation = _generation;

    if (!_statusChecked) {
      try {
        final status = await backend.status();
        if (_stale(generation)) return;
        _statusChecked = true;
        _indexEmpty = status.isEmpty;
      } catch (e) {
        if (_stale(generation)) return;
        _statusChecked = true;
        _indexEmpty = true;
        _unavailable = _reasonOf(e);
      }
    }
    if (_indexEmpty) {
      _fail(_unavailable ?? SearchUnavailableReason.emptyIndex);
      return;
    }

    Object? firstError;
    Future<List<SessionHit>?> loadSessions() async {
      try {
        return await backend.sessions(query);
      } catch (e) {
        firstError ??= e;
        return null;
      }
    }

    Future<MessageSearchResult?> loadMessages() async {
      try {
        return await backend.messages(query);
      } catch (e) {
        firstError ??= e;
        return null;
      }
    }

    final results = await Future.wait<Object?>(<Future<Object?>>[
      loadSessions(),
      loadMessages(),
    ]);
    if (_stale(generation)) return;

    final sessions = results[0] as List<SessionHit>?;
    final messages = results[1] as MessageSearchResult?;
    if (sessions == null && messages == null) {
      _fail(_reasonOf(firstError));
      return;
    }
    _sessions = sessions ?? const <SessionHit>[];
    _messages = messages;
    _partial = sessions == null || messages == null;
    _phase = SearchPhase.results;
    _unavailable = null;
    _notify();
  }

  bool _stale(int generation) => _disposed || generation != _generation;

  SearchUnavailableReason _reasonOf(Object? error) {
    if (error is SearchUnavailableException) return error.reason;
    if (error == null) return SearchUnavailableReason.failed;
    return classifySearchError(error).reason;
  }

  void _reset() {
    _phase = SearchPhase.idle;
    _unavailable = null;
    _sessions = const <SessionHit>[];
    _messages = null;
    _partial = false;
  }

  void _fail(SearchUnavailableReason reason) {
    _phase = SearchPhase.unavailable;
    _unavailable = reason;
    _sessions = const <SessionHit>[];
    _messages = null;
    _partial = false;
    _notify();
  }

  void _notify() {
    if (_disposed) return;
    notifyListeners();
  }
}
