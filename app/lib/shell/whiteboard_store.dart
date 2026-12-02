import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart';

/// B5: whiteboard mentions are device-local on mobile (Main 2026-12-02: "not
/// a hub service, it is a UI-local store in the original. Make it
/// device-local on mobile from a local store."). Mirrors the original
/// useWhiteboardStore shape: per-workspace board list, selection carries the
/// boardId (pane callback onWhiteboardMentionSelected).
class WhiteboardBoard {
  const WhiteboardBoard(
      {required this.id, required this.name, required this.updatedAt});

  factory WhiteboardBoard.fromJson(Map<String, dynamic> j) => WhiteboardBoard(
        id: '${j['id']}',
        name: '${j['name'] ?? ''}',
        updatedAt: (j['updatedAt'] as num?)?.toInt() ?? 0,
      );

  final String id;
  final String name;

  /// Milliseconds since epoch.
  final int updatedAt;

  Map<String, dynamic> toJson() => {'id': id, 'name': name, 'updatedAt': updatedAt};
}

/// Workspace key for the local store, mirroring the original
/// buildWhiteboardWorkspaceKey({workspacePath, workspaceIdentity}).
String whiteboardWorkspaceKey(WorkspaceKey ws) =>
    ws.identity.isEmpty ? ws.path : '${ws.identity}:${ws.path}';

class WhiteboardStore {
  WhiteboardStore(this._kv);
  final KvStore _kv;

  static String _key(String workspaceKey) => 'whiteboards:$workspaceKey';

  /// Boards of one workspace, most recently updated first.
  List<WhiteboardBoard> boards(String workspaceKey) {
    final raw = _kv.getItem(_key(workspaceKey));
    if (raw == null) return const [];
    try {
      final j = jsonDecode(raw);
      final list = j is Map ? j['boards'] : null;
      if (list is! List) return const [];
      final boards = [
        for (final b in list)
          if (b is Map) WhiteboardBoard.fromJson(b.cast<String, dynamic>()),
      ];
      boards.sort((a, b) => b.updatedAt.compareTo(a.updatedAt));
      return boards;
    } catch (_) {
      return const [];
    }
  }

  void putBoard(String workspaceKey, WhiteboardBoard board) {
    final list = [...boards(workspaceKey)];
    final i = list.indexWhere((b) => b.id == board.id);
    if (i == -1) {
      list.add(board);
    } else {
      list[i] = board;
    }
    _kv.setItem(_key(workspaceKey),
        jsonEncode({'boards': [for (final b in list) b.toJson()]}));
  }

  void removeBoard(String workspaceKey, String boardId) {
    final list = [
      for (final b in boards(workspaceKey))
        if (b.id != boardId) b,
    ];
    _kv.setItem(_key(workspaceKey),
        jsonEncode({'boards': [for (final b in list) b.toJson()]}));
  }
}

final whiteboardStoreProvider =
    Provider<WhiteboardStore>((ref) => WhiteboardStore(ref.watch(kvStoreProvider)));

/// Boards of one workspace key, for the mention panel once the whiteboard
/// chip kind lands in the composer (deferred: ReevChipKind has no whiteboard
/// kind yet; strings chatMentionWhiteboards* are already in reev_l10n).
final whiteboardBoardsProvider = Provider.family
    .autoDispose<List<WhiteboardBoard>, String>(
        (ref, workspaceKey) => ref.watch(whiteboardStoreProvider).boards(workspaceKey));
