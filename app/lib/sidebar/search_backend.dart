import '../shell/host_services.dart' show HostRpc;

/// Wire models and the RPC adapter for the hub `search` channel.
///
/// Contract, as the backend declares it
/// (backend/crates/reev-fts/src/hub.rs:27-31, METHODS; the channel is
/// registered at backend/crates/reev-hub/src/search.rs:159 as
/// channel "search", commands messages/sessions/findInSession/sync/status, so
/// the app calls `host/search/<command>` through [HostRpc]):
///
///   search.messages {query, sessionId?, projectId?, role?, since?, until?,
///                    limit? 1..100 (default 20), offset?, prefixLast?,
///                    bestPerSession?}
///     -> {degraded: bool,
///         hits: [{messageId, sessionId, sessionTitle, seq, role, ts, score,
///                 snippet, highlights: [[start,end]]}]}
///        highlights are UTF-16 offsets into snippet.
///   search.sessions {query, limit? 1..100}
///     -> {sessions: [{sessionId, title, projectId, updatedAt, score}]}
///   search.status {}
///     -> {sessions, messages, schemaVersion, normVersion, rebuiltOnOpen,
///         cliStoreConfigured}
///
/// Failures come back as `search.<code>` with the JSON error in the message,
/// which the transport rethrows as TransportError(other, '<code>: <json>').

/// One message hit from `search.messages`.
class MessageHit {
  const MessageHit({
    required this.messageId,
    required this.sessionId,
    required this.sessionTitle,
    required this.seq,
    required this.role,
    required this.ts,
    required this.score,
    required this.snippet,
    required this.highlights,
  });

  final String messageId;
  final String sessionId;
  final String sessionTitle;
  final int seq;
  final String role;

  /// Raw index stamp. The contract does not say whether this is seconds or
  /// milliseconds, so nothing renders it as a time (see task_search_sheet).
  final int ts;
  final double score;

  /// Context around the match, built by the index.
  final String snippet;

  /// UTF-16 offsets into [snippet]. Dart strings are UTF-16, so these index
  /// [snippet] directly; [normalizeHighlights] clamps them before use.
  final List<(int, int)> highlights;

  /// Null when the hit has no session or no snippet: a row with no text to
  /// show is not a result, so it is dropped rather than rendered blank.
  static MessageHit? fromJson(Map<String, dynamic> j) {
    final sessionId = _str(j['sessionId']);
    final snippet = _str(j['snippet']);
    if (sessionId.isEmpty || snippet.isEmpty) return null;
    return MessageHit(
      messageId: _str(j['messageId']),
      sessionId: sessionId,
      sessionTitle: _str(j['sessionTitle']),
      seq: _int(j['seq']),
      role: _str(j['role']),
      ts: _int(j['ts']),
      score: _double(j['score']),
      snippet: snippet,
      highlights: _spans(j['highlights']),
    );
  }
}

/// One title hit from `search.sessions`.
class SessionHit {
  const SessionHit({
    required this.sessionId,
    required this.title,
    required this.projectId,
    required this.updatedAt,
    required this.score,
  });

  final String sessionId;
  final String title;
  final String projectId;

  /// Raw index stamp (units undocumented, same as [MessageHit.ts]).
  final int updatedAt;
  final double score;

  /// Null when the hit has no session id: there is nothing to open.
  static SessionHit? fromJson(Map<String, dynamic> j) {
    final sessionId = _str(j['sessionId']);
    if (sessionId.isEmpty) return null;
    return SessionHit(
      sessionId: sessionId,
      title: _str(j['title']),
      projectId: _str(j['projectId']),
      updatedAt: _int(j['updatedAt']),
      score: _double(j['score']),
    );
  }
}

/// `search.status` result. [isEmpty] is the honest "the index has nothing in
/// it yet" signal: on the phone the index is fed from a CLI store that is not
/// configured (backend/crates/reev-android/src/lib.rs:376 `cli_db: None`), so
/// the channel answers correctly with zero rows.
class SearchIndexStatus {
  const SearchIndexStatus({
    required this.sessions,
    required this.messages,
    required this.cliStoreConfigured,
  });

  final int sessions;
  final int messages;
  final bool cliStoreConfigured;

  bool get isEmpty => sessions == 0 && messages == 0;

  factory SearchIndexStatus.fromJson(Map<String, dynamic> j) => SearchIndexStatus(
        sessions: _int(j['sessions']),
        messages: _int(j['messages']),
        cliStoreConfigured: j['cliStoreConfigured'] == true,
      );
}

/// `search.messages` result: the hits plus the index's own degraded flag
/// (true = the query matched more than the adaptive cap, so the newest
/// matches were served instead of the ranked ones; reev-hub search.rs
/// ADAPTIVE_CAP).
class MessageSearchResult {
  const MessageSearchResult({required this.hits, required this.degraded});

  final List<MessageHit> hits;
  final bool degraded;

  static const MessageSearchResult empty =
      MessageSearchResult(hits: <MessageHit>[], degraded: false);
}

/// Why search cannot answer. Each reason has its own honest UI text; none of
/// them means "no results".
enum SearchUnavailableReason {
  /// No WS transport yet (offline, still connecting, or tests/fixtures).
  noTransport,

  /// The hub has no `search` channel (older build).
  noChannel,

  /// The channel answers but the index holds nothing yet.
  emptyIndex,

  /// The call failed for another reason (transport error, bad params).
  failed,
}

class SearchUnavailableException implements Exception {
  const SearchUnavailableException(this.reason, [this.detail = '']);

  final SearchUnavailableReason reason;

  /// Wire text, kept for diagnostics only: never rendered to the user.
  final String detail;

  @override
  String toString() => 'SearchUnavailableException($reason, $detail)';
}

/// The surface the sheet's controller talks to. Tests implement this
/// directly; [HubSearchBackend] is the only production implementation.
abstract class SearchBackend {
  Future<SearchIndexStatus> status();
  Future<MessageSearchResult> messages(String query);
  Future<List<SessionHit>> sessions(String query);
}

/// Hub-backed implementation. [rpc] is read on every call because the WS
/// transport can connect after the sheet is already open.
class HubSearchBackend implements SearchBackend {
  HubSearchBackend(this.rpc);

  final HostRpc? Function() rpc;

  static const String messagesMethod = 'host/search/messages';
  static const String sessionsMethod = 'host/search/sessions';
  static const String statusMethod = 'host/search/status';

  /// The channel clamps 1..100 and defaults to 20. 20 per group is what the
  /// sheet shows before scrolling; the UI stays cheap because the parse and
  /// the row build are bounded by this number.
  static const int limit = 20;

  @override
  Future<SearchIndexStatus> status() async =>
      SearchIndexStatus.fromJson(_map(await _call(statusMethod, const <String, dynamic>{})));

  @override
  Future<MessageSearchResult> messages(String query) async {
    final res = _map(await _call(messagesMethod, <String, dynamic>{
      'query': query,
      'limit': limit,
    }));
    final hits = <MessageHit>[];
    for (final j in _maps(res['hits'])) {
      final hit = MessageHit.fromJson(j);
      if (hit != null) hits.add(hit);
    }
    return MessageSearchResult(hits: hits, degraded: res['degraded'] == true);
  }

  @override
  Future<List<SessionHit>> sessions(String query) async {
    final res = _map(await _call(sessionsMethod, <String, dynamic>{
      'query': query,
      'limit': limit,
    }));
    final hits = <SessionHit>[];
    for (final j in _maps(res['sessions'])) {
      final hit = SessionHit.fromJson(j);
      if (hit != null) hits.add(hit);
    }
    return hits;
  }

  Future<Object?> _call(String method, Map<String, dynamic> params) async {
    final f = rpc();
    if (f == null) {
      throw const SearchUnavailableException(SearchUnavailableReason.noTransport);
    }
    try {
      return await f(method, params);
    } catch (e) {
      throw classifySearchError(e);
    }
  }
}

/// Maps a hub/transport error onto a [SearchUnavailableReason]. The transport
/// keeps the wire code in the message text ('<code>: <json>'), so the code is
/// matched there; an unrecognized failure stays [SearchUnavailableReason.failed]
/// rather than being reported as "no results".
SearchUnavailableException classifySearchError(Object error) {
  final text = error.toString();
  if (text.contains('unknownCommand') || text.contains('unknownChannel')) {
    return SearchUnavailableException(SearchUnavailableReason.noChannel, text);
  }
  if (text.contains('no_cli_store')) {
    return SearchUnavailableException(SearchUnavailableReason.emptyIndex, text);
  }
  return SearchUnavailableException(SearchUnavailableReason.failed, text);
}

Map<String, dynamic> _map(Object? o) =>
    o is Map ? o.cast<String, dynamic>() : const <String, dynamic>{};

List<Map<String, dynamic>> _maps(Object? o) => o is List
    ? <Map<String, dynamic>>[
        for (final e in o)
          if (e is Map) e.cast<String, dynamic>()
      ]
    : const <Map<String, dynamic>>[];

String _str(Object? v) => v is String ? v : (v == null ? '' : '$v');

int _int(Object? v) {
  if (v is num) return v.toInt();
  if (v is String) return int.tryParse(v) ?? 0;
  return 0;
}

double _double(Object? v) {
  if (v is num) return v.toDouble();
  if (v is String) return double.tryParse(v) ?? 0;
  return 0;
}

List<(int, int)> _spans(Object? v) {
  if (v is! List) return const <(int, int)>[];
  final out = <(int, int)>[];
  for (final e in v) {
    if (e is! List || e.length < 2) continue;
    final start = _int(e[0]);
    final end = _int(e[1]);
    if (end > start) out.add((start, end));
  }
  return out;
}
