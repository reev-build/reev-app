import 'dart:convert';

/// Port of shared/zcode-protocol-v4/workflow-runs-delta.ts (apply side).
/// State shape: `{revision: int, runs: [run...]}`; a run is a JSON map with
/// `actors` and `nodes` arrays whose entries are keyed by `(siteId, ordinal)`.
typedef J = Map<String, dynamic>;

/// Header keys whose schema does not accept `undefined` (runId, status, usage).
const _requiredHeaderKeys = ['runId', 'status', 'usage'];

String _entryKey(Map e) => '${e['siteId']}\u0000${e['ordinal']}';

bool isCompleteWorkflowRunHeader(Object? header) =>
    header is Map && _requiredHeaderKeys.every((k) => header[k] != null);

List<J> _runs(J? s) => ((s?['runs'] as List?) ?? const []).cast<J>();
int _rev(J? s) => (s?['revision'] as int?) ?? 0;

J applyWorkflowRunUpdated(J? state, J delta) {
  final runs = _runs(state);
  final revision = _rev(state) > (delta['revision'] as int) ? _rev(state) : delta['revision'] as int;
  final index = runs.indexWhere((r) => r['runId'] == delta['runId']);
  if (index < 0) {
    if (!isCompleteWorkflowRunHeader(delta['run'])) {
      return state != null && _rev(state) == revision ? state : {'revision': revision, 'runs': runs};
    }
    final born = <String, dynamic>{
      ...(delta['run'] as J),
      'actors': [...((delta['actors'] as List?) ?? const [])],
      'nodes': [...((delta['nodes'] as List?) ?? const [])],
    };
    return {'revision': revision, 'runs': [...runs, born]};
  }
  final existing = runs[index];
  final merged = <String, dynamic>{...existing, ...?(delta['run'] as J?)};
  for (final k in (delta['cleared'] as List?) ?? const []) {
    merged.remove(k);
  }
  final actors = _removeEntries((existing['actors'] as List).cast<J>(), delta['removedActors'] as List?);
  final nodes = _removeEntries((existing['nodes'] as List).cast<J>(), delta['removedNodes'] as List?);
  if (!identical(actors, existing['actors'])) merged['actors'] = actors;
  if (!identical(nodes, existing['nodes'])) merged['nodes'] = nodes;
  final da = delta['actors'] as List?, dn = delta['nodes'] as List?;
  if (da != null && da.isNotEmpty) merged['actors'] = _upsert(actors, da.cast<J>());
  if (dn != null && dn.isNotEmpty) merged['nodes'] = _upsert(nodes, dn.cast<J>());
  final next = [...runs];
  next[index] = merged;
  return {'revision': revision, 'runs': next};
}

J applyWorkflowRunRemoved(J? state, J delta) {
  final runs = _runs(state);
  final revision = _rev(state) > (delta['revision'] as int) ? _rev(state) : delta['revision'] as int;
  final remaining = runs.where((r) => r['runId'] != delta['runId']).toList();
  if (remaining.length == runs.length) {
    return state != null && _rev(state) == revision ? state : {'revision': revision, 'runs': runs};
  }
  return {'revision': revision, 'runs': remaining};
}

List<J> _removeEntries(List<J> current, List? removed) {
  if (removed == null || removed.isEmpty) return current;
  final dropped = removed.map((e) => _entryKey(e as Map)).toSet();
  final next = current.where((e) => !dropped.contains(_entryKey(e))).toList();
  return next.length == current.length ? current : next;
}

List<J> _upsert(List<J> current, List<J> incoming) {
  final next = [...current];
  final idx = <String, int>{for (var i = 0; i < next.length; i++) _entryKey(next[i]): i};
  for (final e in incoming) {
    final k = _entryKey(e);
    final i = idx[k];
    if (i == null) {
      idx[k] = next.length;
      next.add(e);
    } else {
      next[i] = e;
    }
  }
  return next;
}

/// Deep JSON equality ignoring key order (for conformance comparison).
bool jsonDeepEqual(Object? a, Object? b) => _canon(a) == _canon(b);

String _canon(Object? v) => jsonEncode(_sortKeys(v));
Object? _sortKeys(Object? v) {
  if (v is Map) {
    final keys = v.keys.map((k) => k as String).toList()..sort();
    return {for (final k in keys) if (v[k] != null || true) k: _sortKeys(v[k])};
  }
  if (v is List) return v.map(_sortKeys).toList();
  return v;
}
