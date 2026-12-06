// Per-workspace command-centre search history, in the app's existing key-value
// store. The reference keeps this locally per workspace with the scope attached
// (commandCenterSearchHistory.ts) and offers push / read / clear; this is the
// same three operations over one key.
import 'dart:convert';

import 'package:reev_state/reev_state.dart' show KvStore;

import 'command_center_model.dart';

/// One remembered search.
class CcHistoryEntry {
  const CcHistoryEntry({required this.query, required this.scope, required this.at});

  final String query;
  final CommandScope scope;

  /// Unix seconds, so a future surface can say "yesterday" without a schema change.
  final int at;

  Map<String, Object?> toJson() =>
      <String, Object?>{'q': query, 'scope': scope.name, 'at': at};

  /// Null on anything unreadable: a corrupt history is dropped, never thrown at
  /// a user who is opening a search box.
  static CcHistoryEntry? fromJson(Object? v) {
    if (v is! Map) return null;
    final q = v['q'];
    if (q is! String || q.trim().isEmpty) return null;
    final scopeName = v['scope'];
    final scope = CommandScope.values.where((s) => s.name == scopeName).firstOrNull;
    final at = v['at'];
    return CcHistoryEntry(
      query: q,
      scope: scope ?? CommandScope.all,
      at: at is int ? at : 0,
    );
  }
}

class CommandCenterHistory {
  CommandCenterHistory(this._kv, {required this.workspacePath});

  final KvStore _kv;
  final String workspacePath;

  /// Newest first, bounded: a search box that remembers a thousand queries is a
  /// search box that is reading a thousand queries on every open.
  static const int limit = 20;

  String get key => 'commandCenter.history.${workspacePath.isEmpty ? '-' : workspacePath}';

  List<CcHistoryEntry> read() {
    final raw = _kv.getItem(key);
    if (raw == null || raw.isEmpty) return const <CcHistoryEntry>[];
    Object? decoded;
    try {
      decoded = jsonDecode(raw);
    } catch (_) {
      return const <CcHistoryEntry>[];
    }
    if (decoded is! List) return const <CcHistoryEntry>[];
    final out = <CcHistoryEntry>[];
    for (final v in decoded) {
      final e = CcHistoryEntry.fromJson(v);
      if (e != null) out.add(e);
    }
    return out;
  }

  /// Records a search. The same query with the same scope moves to the front
  /// instead of appearing twice, which is what "recent" has to mean for it to be
  /// useful.
  void push(String query, CommandScope scope, {int? at}) {
    final q = query.trim();
    if (q.isEmpty) return;
    final entry = CcHistoryEntry(query: q, scope: scope, at: at ?? _now());
    final next = <CcHistoryEntry>[
      entry,
      for (final e in read())
        if (!(e.query == q && e.scope == scope)) e,
    ];
    _write(next.length > limit ? next.sublist(0, limit) : next);
  }

  void clear() => _kv.removeItem(key);

  void _write(List<CcHistoryEntry> entries) {
    try {
      _kv.setItem(key, jsonEncode([for (final e in entries) e.toJson()]));
    } catch (_) {
      // A full or disabled store must not break the search box: the history is
      // a convenience, and losing it is the failure the user already expects.
    }
  }

  int _now() => DateTime.now().millisecondsSinceEpoch ~/ 1000;
}
