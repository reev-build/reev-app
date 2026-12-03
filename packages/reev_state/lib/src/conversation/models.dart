/// Wire-faithful models. Rows stay `Map<String,dynamic>` (the protocol has
/// ~20 row kinds and evolves); typed accessors cover what the reducer needs.
typedef Row = Map<String, dynamic>;

int rowId(Row r) => r['rowId'] as int;

class RowsWindow {
  const RowsWindow({this.window = const [], this.totalCount = 0, this.firstRowId});
  final List<Row> window;
  final int totalCount;
  final int? firstRowId;

  RowsWindow copyWith({List<Row>? window, int? totalCount, Object? firstRowId = _keep}) =>
      RowsWindow(
        window: window ?? this.window,
        totalCount: totalCount ?? this.totalCount,
        firstRowId: identical(firstRowId, _keep) ? this.firstRowId : firstRowId as int?,
      );

  factory RowsWindow.fromJson(Map<String, dynamic> j) => RowsWindow(
        window: (j['window'] as List? ?? const []).cast<Row>(),
        totalCount: (j['totalCount'] as int?) ?? 0,
        firstRowId: j['firstRowId'] as int?,
      );
}

const Object _keep = Object();

class ConversationSnapshot {
  ConversationSnapshot({
    required this.seq,
    this.rows = const RowsWindow(),
    List<Map<String, dynamic>>? queueItems,
    List<Map<String, dynamic>>? pendingCommands,
    this.workflowRuns,
    Map<String, dynamic> rest = const {},
  }) : rest = {
          ...rest,
          if (queueItems != null) 'queue': {...?(rest['queue'] as Map<String, dynamic>?), 'items': queueItems},
          if (pendingCommands != null) 'pendingCommands': pendingCommands,
        };

  /// Alignment watermark (R-03).
  final int seq;
  final RowsWindow rows;

  /// `{revision, runs: [...]}` or null (never seen).
  final Map<String, dynamic>? workflowRuns;

  /// Every other snapshot key (control, queue, pendingCommands, usage, goal,
  /// meta ...), wire-faithful. `state.updated` patches replace keys
  /// wholesale, never deep-merge.
  final Map<String, dynamic> rest;

  /// Projection revision (snapshot `revision`, advanced by `state.updated.revision`), or null.
  int? get revision => rest['revision'] as int?;

  List<Map<String, dynamic>> get queueItems =>
      (((rest['queue'] as Map?)?['items']) as List? ?? const []).cast<Map<String, dynamic>>();
  /// Raw `pendingInteractions` entries (permission / elicitation requests). Item schema is
  /// NOT in the Rust crate; read fields defensively (e.g. `interactionId`/`requestId`, `kind`).
  List<Map<String, dynamic>> get pendingInteractions =>
      (rest['pendingInteractions'] as List? ?? const []).cast<Map<String, dynamic>>();
  List<Map<String, dynamic>> get pendingCommands =>
      (rest['pendingCommands'] as List? ?? const []).cast<Map<String, dynamic>>();

  /// `snapshot.backgroundWorks`: running background jobs for the session
  /// (`{workId, kind, title, status}` per the v4 protocol). Rendered by the
  /// status panel in the reference, not as its own list.
  List<Map<String, dynamic>> get backgroundWorks =>
      (rest['backgroundWorks'] as List? ?? const []).cast<Map<String, dynamic>>();

  /// `snapshot.subagents`: the v4 subagent projection
  /// (`{revision, childSessionIds: string[], running: [...], endedTotal}`).
  Map<String, dynamic>? get subagents =>
      rest['subagents'] as Map<String, dynamic>?;

  /// `subagents.running`: the live child sessions. Each entry carries the
  /// engine's own `childSessionId` - the id the child session is mounted
  /// under, which is what a side tab has to open. Nothing here is a
  /// client-side alias.
  List<Map<String, dynamic>> get runningSubagents =>
      ((subagents?['running']) as List? ?? const [])
          .cast<Map<String, dynamic>>();

  /// `subagents.childSessionIds`: every child session the engine has mounted
  /// for this conversation, running or ended.
  Set<String> get subagentChildSessionIds => {
        for (final id in (subagents?['childSessionIds'] as List? ?? const []))
          if (id is String) id
      };

  ConversationSnapshot copyWith({
    int? seq,
    RowsWindow? rows,
    Object? workflowRuns = _keep,
    Map<String, dynamic>? rest,
  }) =>
      ConversationSnapshot(
        seq: seq ?? this.seq,
        rows: rows ?? this.rows,
        workflowRuns: identical(workflowRuns, _keep)
            ? this.workflowRuns
            : workflowRuns as Map<String, dynamic>?,
        rest: rest ?? this.rest,
      );

  factory ConversationSnapshot.fromJson(Map<String, dynamic> j) {
    const known = {'seq', 'rows', 'workflowRuns'};
    return ConversationSnapshot(
      seq: (j['seq'] as int?) ?? 0,
      rows: j['rows'] is Map<String, dynamic>
          ? RowsWindow.fromJson(j['rows'] as Map<String, dynamic>)
          : const RowsWindow(),
      workflowRuns: j['workflowRuns'] as Map<String, dynamic>?,
      rest: {for (final e in j.entries) if (!known.contains(e.key)) e.key: e.value},
    );
  }
}

/// Topic frame: a snapshot, or a delta batch covering `(fromSeq, toSeq]`.
class ConversationFrame {
  ConversationFrame.snapshot(ConversationSnapshot this.snapshot,
      {required this.toSeq, this.delivery})
      : deltas = null,
        fromSeq = 0;
  const ConversationFrame.deltas(List<Map<String, dynamic>> this.deltas,
      {required this.fromSeq, required this.toSeq, this.delivery})
      : snapshot = null;

  /// Wire delivery kind: `initial` | `online` | `recovery`. Null (fakes, old callers) is
  /// treated like `initial`. Only `online` deltas are coalesced and gap-checked as live traffic.
  final String? delivery;
  final ConversationSnapshot? snapshot;
  final List<Map<String, dynamic>>? deltas;
  final int fromSeq;
  final int toSeq;
  bool get isSnapshot => snapshot != null;
}

/// Overlay entry: command sent, not yet confirmed by the projection.
class OptimisticCommand {
  const OptimisticCommand(this.commandId, this.type, this.issuedAt);
  final String commandId;
  final String type;
  final int issuedAt;
}
