import 'models.dart';
import 'workflow_runs_delta.dart';

/// Canonical delta semantics (port of shared/zcode-protocol-v4/apply.ts).
/// Pure; input snapshot is never mutated.
ConversationSnapshot applyDelta(ConversationSnapshot s, Map<String, dynamic> d) {
  switch (d['op']) {
    case 'row.appended':
      {
        final row = d['row'] as Row;
        // A row id is unique in the projection, so an append carrying an id
        // that is already in the window is the same row arriving twice, not a
        // second row. The pane keys every row on its id (timeline.dart builds
        // one GlobalKey per row.id), so a duplicated id hands two widgets one
        // key: an assertion in debug and undefined reparenting in release. The
        // wire dedupes the one producer of duplicates we know of (a tool.call
        // repeated without a dedupe by id); this is the projection refusing to
        // depend on that. The later arrival wins and the counts do not move -
        // the row was counted when it first arrived, and a duplicate is not a
        // new row however it is spelled.
        final i = s.rows.window.indexWhere((r) => rowId(r) == rowId(row));
        if (i != -1) {
          final w = [...s.rows.window];
          w[i] = row;
          return s.copyWith(rows: s.rows.copyWith(window: w));
        }
        return s.copyWith(
          rows: s.rows.copyWith(
            window: [...s.rows.window, row],
            totalCount: s.rows.totalCount + 1,
            firstRowId: s.rows.firstRowId ?? rowId(row),
          ),
        );
      }
    case 'row.upserted':
      {
        final row = d['row'] as Row;
        final i = s.rows.window.indexWhere((r) => rowId(r) == rowId(row));
        if (i == -1) return s; // §4.3: unloaded row = no-op
        final w = [...s.rows.window];
        w[i] = row;
        return s.copyWith(rows: s.rows.copyWith(window: w));
      }
    case 'row.removed':
      {
        final from = d['fromRowId'] as int;
        final w = s.rows.window.where((r) => rowId(r) < from).toList();
        final removed = s.rows.window.length - w.length;
        final all = s.rows.firstRowId != null && from <= s.rows.firstRowId!;
        return s.copyWith(
          rows: s.rows.copyWith(
            window: w,
            totalCount: all ? 0 : (s.rows.totalCount - removed).clamp(0, 1 << 31),
            firstRowId: all ? null : s.rows.firstRowId,
          ),
        );
      }
    case 'row.delta':
      {
        final id = d['rowId'] as int;
        final i = s.rows.window.indexWhere((r) => rowId(r) == id);
        if (i == -1) return s;
        final w = [...s.rows.window];
        w[i] = _appendToRow(w[i], d['path'] as String, d['append'] as String);
        return s.copyWith(rows: s.rows.copyWith(window: w));
      }
    case 'state.updated':
      {
        // key-level replacement, never deep merge
        final patch = (d['patch'] as Map).cast<String, dynamic>();
        var out = s;
        final rest = {...s.rest};
        for (final e in patch.entries) {
          if (e.key == 'workflowRuns') {
            out = out.copyWith(workflowRuns: e.value as Map<String, dynamic>?);
          } else if (e.key == 'rows') {
            // rows are only changed through row.* ops; ignore (protocol never patches it)
          } else {
            rest[e.key] = e.value;
          }
        }
        // structural batches carry the projection revision (CAS `baseRevision` for commands)
        final rv = d['revision'];
        if (rv is int && rv >= ((rest['revision'] as int?) ?? 0)) rest['revision'] = rv;
        return out.copyWith(rest: rest);
      }
    case 'workflowRun.updated':
      return s.copyWith(workflowRuns: applyWorkflowRunUpdated(s.workflowRuns, d));
    case 'workflowRun.removed':
      return s.copyWith(workflowRuns: applyWorkflowRunRemoved(s.workflowRuns, d));
    // live-only notifications do not change the snapshot
    case 'pluginUi.resourceUpdated':
    case 'pluginUi.resourceListChanged':
    case 'pluginUi.instanceClosed':
    case 'pluginUi.appToolCall':
    default:
      return s;
  }
}

ConversationSnapshot applyDeltas(ConversationSnapshot s, Iterable<Map<String, dynamic>> ds) {
  var cur = s;
  for (final d in ds) {
    cur = applyDelta(cur, d);
  }
  return cur;
}

Row _appendToRow(Row row, String path, String append) {
  final kind = row['kind'];
  switch (path) {
    case 'text':
      if (kind == 'assistantText' || kind == 'reasoning') {
        return {...row, 'text': '${row['text'] ?? ''}$append'};
      }
    case 'inputText':
      if (kind == 'toolCall') return {...row, 'inputText': '${row['inputText'] ?? ''}$append'};
    case 'output.text':
      if (kind == 'toolCall' && row['output'] is Map) {
        final o = (row['output'] as Map).cast<String, dynamic>();
        return {...row, 'output': {...o, 'text': '${o['text'] ?? ''}$append'}};
      }
    case 'summaryText':
      if (kind == 'subagent') return {...row, 'summaryText': '${row['summaryText'] ?? ''}$append'};
  }
  return row;
}

// ---- window helpers (ports of exported pure functions) ----

bool hasOlderRows(ConversationSnapshot? s) {
  if (s == null) return false;
  if (s.rows.window.isEmpty || s.rows.firstRowId == null) return false;
  return rowId(s.rows.window.first) > s.rows.firstRowId!;
}

bool shouldAutoLoadIncompleteLeadingTurn(ConversationSnapshot? s, bool loadingOlder) {
  if (loadingOlder || s == null || !hasOlderRows(s)) return false;
  final lead = s.rows.window.first['turnId'];
  if (lead == null) return false;
  return !s.rows.window.any((r) => r['turnId'] == lead && r['kind'] == 'turnHeader');
}

const autoLoadIncompleteTurnMaxWindows = 3;
const projectionWindowMaxRows = 800;

class AutoLoadAttempts {
  const AutoLoadAttempts(this.key, this.count);
  final String key;
  final int count;
}

/// Null = cap reached; otherwise new state. Scope change resets the counter.
AutoLoadAttempts? nextAutoLoadAttempts(AutoLoadAttempts cur, String scopeKey) {
  final scoped = cur.key == scopeKey ? cur : AutoLoadAttempts(scopeKey, 0);
  if (scoped.count >= autoLoadIncompleteTurnMaxWindows) return null;
  return AutoLoadAttempts(scopeKey, scoped.count + 1);
}

/// Merge fetched older rows in front of the window; null = nothing to merge.
List<Row>? mergeOlderRows(List<Row> window, List<Row> fetched) {
  final first = window.isEmpty ? 1 << 62 : rowId(window.first);
  final older = fetched.where((r) => rowId(r) < first).toList();
  if (older.isEmpty) return null;
  return [...older, ...window];
}

/// Keeps the newest [projectionWindowMaxRows]; same reference if within cap.
List<Row> evictExcessOlderRows(List<Row> window) =>
    window.length <= projectionWindowMaxRows
        ? window
        : window.sublist(window.length - projectionWindowMaxRows);
