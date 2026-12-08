import 'reev_ws_client.dart';

/// Client for the hub's `host/zcode-session/*` service (agent-core overlay6,
/// engine overlay7): turn entry + control commands, and the typed push union
/// on channel `zcode-session`.
///
/// Wire contract (verified against the overlay sources):
/// - Commands are RPC methods `host/zcode-session/<cmd>`.
/// - Pushes arrive as `ReevEvent('zcode-session/event', {sessionId, event})`
///   where `event.type` is `session.event` (live CLI envelope: streaming
///   tokens, turn lifecycle, tool events), `state.updated`, or a host request
///   (`permission.request` / `userInput.request`) answered with
///   [ZcodeSessionApi.resolveInteraction].
/// No channel-subscribe RPC exists: the hub forwards the channel once the
/// socket is up.
sealed class ZcodePush {
  const ZcodePush(this.sessionId);
  final String sessionId;
}

/// A live CLI event envelope: `{eventId, seq, sessionId, timestamp, traceId,
/// turnId, type, payload}`. Streaming text arrives as type `model.streaming`
/// with payload `{assistantMessageId, delta, done, kind}` where kind is
/// `text_delta` | `reasoning_delta` | `tool_input_delta`.
class ZcodeSessionEvent extends ZcodePush {
  const ZcodeSessionEvent(super.sessionId, this.envelope);
  final Map<String, Object?> envelope;
  String get type => '${envelope['type']}';
  Map<String, Object?> get payload =>
      (envelope['payload'] as Map?)?.cast<String, Object?>() ?? const {};
}

/// Session state notification (snapshot-adjacent fields changed server-side).
class ZcodeStateUpdated extends ZcodePush {
  const ZcodeStateUpdated(super.sessionId, this.notification);
  final Map<String, Object?> notification;
}

/// The agent asks for a permission decision; answer via resolveInteraction.
class ZcodePermissionRequest extends ZcodePush {
  const ZcodePermissionRequest(super.sessionId, this.request);
  final Map<String, Object?> request;
  String get requestId => '${request['requestId']}';
}

/// The agent asks for free-form user input; answer via resolveInteraction.
class ZcodeUserInputRequest extends ZcodePush {
  const ZcodeUserInputRequest(super.sessionId, this.request);
  final Map<String, Object?> request;
  String get requestId => '${request['requestId']}';
}

ZcodePush? parseZcodePush(Map<String, Object?> p) {
  final sid = '${p['sessionId']}';
  final ev = (p['event'] as Map?)?.cast<String, Object?>();
  if (ev == null) return null;
  switch (ev['type']) {
    case 'session.event':
      final env = (ev['event'] as Map?)?.cast<String, Object?>();
      return env == null ? null : ZcodeSessionEvent(sid, env);
    case 'state.updated':
      return ZcodeStateUpdated(
          sid, (ev['notification'] as Map?)?.cast<String, Object?>() ?? const {});
    case 'permission.request':
      return ZcodePermissionRequest(
          sid, (ev['request'] as Map?)?.cast<String, Object?>() ?? const {});
    case 'userInput.request':
      return ZcodeUserInputRequest(
          sid, (ev['request'] as Map?)?.cast<String, Object?>() ?? const {});
  }
  return null;
}

class ZcodeSessionApi {
  ZcodeSessionApi(this._client);
  final ReevWsClient _client;

  Future<Object?> _cmd(String cmd, Map<String, Object?> params) =>
      _client.request('host/zcode-session/$cmd', params);

  /// `readModelTrajectory`: the model calls of a turn, oldest first, as the engine recorded them
  /// (crates/reev-agent-core/src/trajectory.rs). With no [turnId] the answer is the session's most
  /// recent calls up to [limit]. `truncated` means the capture dropped something - the per-turn
  /// ceiling, the limit asked for, or the oldest records of a turn the file bound rolled away - so a
  /// caller that shows "2 calls" can also say the list is short.
  Future<({String? turnId, List<Map<String, Object?>> records, bool truncated})>
      readModelTrajectory(String sessionId, {String? turnId, int? limit}) async {
    final r = await _cmd('readModelTrajectory', {
      'sessionId': sessionId,
      if (turnId != null) 'turnId': turnId,
      if (limit != null) 'limit': limit,
    });
    final m = (r as Map?)?.cast<String, Object?>() ?? const {};
    final recs = (m['records'] as List?) ?? const [];
    return (
      turnId: m['turnId'] as String?,
      records: [
        for (final x in recs)
          if (x is Map) x.cast<String, Object?>(),
      ],
      truncated: m['truncated'] == true,
    );
  }

  /// Create a session on a workspace (the original session-creation RPC; the
  /// v4/command `createSession` type is NOT a creation path: its envelope
  /// carries no sessionId, so the hub's command inbox rejects it with
  /// `proto.sessionNotFound`). The client may pick the id via [sessionId];
  /// [deferred] maps to `persistence:'deferred'` for draft prewarm. Returns
  /// the session snapshot; the canonical id is at `['session']['sessionId']`.
  Future<Map<String, Object?>> createSession({
    required String workspacePath,
    String? workspaceIdentity,
    String? sessionId,
    String? mode,
    bool deferred = false,
  }) async {
    final r = await _cmd('createSession', {
      'workspacePath': workspacePath,
      if (workspaceIdentity != null && workspaceIdentity.trim().isNotEmpty)
        'workspaceIdentity': workspaceIdentity,
      if (sessionId != null) 'sessionId': sessionId,
      if (mode != null) 'mode': mode,
      if (deferred) 'persistence': 'deferred',
    });
    return (r as Map).cast<String, Object?>();
  }

  /// Seed a session from history that came from elsewhere (a Claude Code
  /// session file the Migration section found). The engine answers
  /// `session/import`, which is `session/create {importedHistory}` plus the
  /// three things an importer needs: it never runs a turn or a model call, it
  /// keeps the source's own `createdAt`/`updatedAt` so the row sorts as when
  /// the conversation happened, and it is idempotent on [sessionId].
  ///
  /// [sessionId] is the import's identity: derive it from the source (see
  /// [importedSessionId]) so a re-scan collides instead of importing twice.
  /// A collision is an answer, not a failure: `alreadyImported` is true and
  /// nothing is written.
  ///
  /// [messages] are `{role: 'user'|'assistant', content, timestamp?}` - the
  /// conversation, not the artifacts: tool calls arrive as their names in the
  /// text and images or attachments do not come across.
  Future<
      ({
        bool imported,
        bool alreadyImported,
        String? sessionId,
        int messageCount,
      })> importSession({
    required String workspacePath,
    required String sessionId,
    required String source,
    required List<Map<String, Object?>> messages,
    String? title,
    int? createdAt,
    String? workspaceIdentity,
    String? mode,
  }) async {
    final r = await _cmd('importSession', {
      'workspacePath': workspacePath,
      'sessionId': sessionId,
      'importedHistory': {
        'source': source,
        if (title != null && title.trim().isNotEmpty) 'title': title,
        if (createdAt != null) 'createdAt': createdAt,
        'messages': messages,
      },
      if (workspaceIdentity != null && workspaceIdentity.trim().isNotEmpty)
        'workspaceIdentity': workspaceIdentity,
      if (mode != null) 'mode': mode,
    });
    final m = (r as Map?)?.cast<String, Object?>() ?? const {};
    final s = m['session'];
    final sid = m['sessionId'] ?? (s is Map ? s['sessionId'] : null);
    return (
      imported: m['imported'] == true,
      alreadyImported: m['alreadyImported'] == true,
      sessionId: sid is String && sid.isNotEmpty ? sid : null,
      messageCount: (m['messageCount'] as num?)?.toInt() ?? 0,
    );
  }

  /// The session id an import of [sourceId] gets, so the same source cannot be
  /// imported twice. The engine only adopts ids that start `ses_`/`sess_` and
  /// refuses anything else rather than aliasing it, which is what makes the id
  /// the idempotency key; the source id is sanitised to the same character set
  /// the engine accepts (`A-Za-z0-9._-`).
  static String importedSessionId(String sourceId) {
    final clean = sourceId.replaceAll(RegExp(r'[^A-Za-z0-9._-]'), '-');
    return 'ses_claude-$clean';
  }

  /// The session id out of a [createSession] snapshot, or null when absent.
  static String? sessionIdOf(Map<String, Object?> snapshot) {
    final s = snapshot['session'];
    if (s is Map && s['sessionId'] is String && (s['sessionId'] as String).isNotEmpty) {
      return s['sessionId'] as String;
    }
    return null;
  }

  /// Turn entry: send a user message into the session.
  /// `sendMessage`, optionally with a per-execution selection: the pair an accelerated
  /// turn carries (the reference's send payload: `modelSelection` plus an optional
  /// `modelExecution`, and an execution without a selection is refused). Credentials in
  /// `modelExecution.requestAuth` belong to that one turn and never reach session state.
  Future<Object?> sendMessage({
    required String sessionId,
    required String content,
    Map<String, Object?>? modelSelection,
    Map<String, Object?>? modelExecution,
  }) {
    if (modelExecution != null && modelSelection == null) {
      return Future.error(ArgumentError(
          'modelExecution requires modelSelection'));
    }
    return _cmd('sendMessage', {
      'sessionId': sessionId,
      'content': content,
      if (modelSelection != null) 'modelSelection': modelSelection,
      if (modelExecution != null) 'modelExecution': modelExecution,
    });
  }

  Future<Object?> stopSession(String sessionId) =>
      _cmd('stopSession', {'sessionId': sessionId});

  Future<Object?> compactSession(String sessionId) =>
      _cmd('compactSession', {'sessionId': sessionId});

  Future<Object?> forkSession(String sessionId) =>
      _cmd('forkSession', {'sessionId': sessionId});

  /// Original plan toggle (separate from the collaboration-mode selector).
  Future<Object?> setPlanEnabled({required String sessionId, required bool enabled}) =>
      _cmd('setPlanEnabled', {'sessionId': sessionId, 'enabled': enabled});

  Future<Object?> setMode({required String sessionId, required String mode}) =>
      _cmd('setMode', {'sessionId': sessionId, 'mode': mode});

  /// Answer a pending permission / user-input request.
  Future<Object?> resolveInteraction({required String requestId, required Object? answer}) =>
      _cmd('resolveInteraction', {'requestId': requestId, 'answer': answer});

  /// Typed stream of every push on the `zcode-session` channel.
  Stream<ZcodePush> get pushes => _client.events
      .where((e) => e.name == 'zcode-session/event' && e.payload is Map)
      .map((e) => parseZcodePush((e.payload as Map).cast<String, Object?>()))
      .where((p) => p != null)
      .cast<ZcodePush>();
}
