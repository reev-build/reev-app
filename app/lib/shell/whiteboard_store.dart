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

  /// Boards of one workspace, most recently updated first, or null when the
  /// stored value exists and could not be decoded.
  ///
  /// Null is not the empty list: an empty list is a store that was read and
  /// holds nothing, null is a store nobody could read. The write path below
  /// depends on the difference, so the two must never be collapsed here.
  List<WhiteboardBoard>? readBoards(String workspaceKey) {
    final raw = _kv.getItem(_key(workspaceKey));
    if (raw == null) return const [];
    try {
      final j = jsonDecode(raw);
      final list = j is Map ? j['boards'] : null;
      if (list is! List) return null;
      final boards = [
        for (final b in list)
          if (b is Map) WhiteboardBoard.fromJson(b.cast<String, dynamic>()),
      ];
      boards.sort((a, b) => b.updatedAt.compareTo(a.updatedAt));
      return boards;
    } catch (_) {
      return null;
    }
  }

  /// The boards for display. A store that could not be read draws as no boards,
  /// because there is nothing to show - but nothing is written back over it;
  /// see [putBoard].
  List<WhiteboardBoard> boards(String workspaceKey) =>
      readBoards(workspaceKey) ?? const [];

  /// Writes the board, or returns false and leaves the device untouched when
  /// the stored boards could not be read.
  ///
  /// Refusing loses this one save. Writing anyway would put this board in place
  /// of every board in a store that may still be recoverable - by hand, or by a
  /// later version that learns the shape that will not decode today - so the
  /// smaller loss is chosen deliberately. Do not "fix" this by reading an
  /// unreadable store as empty.
  bool putBoard(String workspaceKey, WhiteboardBoard board) {
    final existing = readBoards(workspaceKey);
    if (existing == null) return false;
    final list = [...existing];
    final i = list.indexWhere((b) => b.id == board.id);
    if (i == -1) {
      list.add(board);
    } else {
      list[i] = board;
    }
    _kv.setItem(_key(workspaceKey),
        jsonEncode({'boards': [for (final b in list) b.toJson()]}));
    return true;
  }

  /// Removes the board, or returns false and leaves the device untouched when
  /// the stored boards could not be read. Same reasoning as [putBoard].
  bool removeBoard(String workspaceKey, String boardId) {
    final existing = readBoards(workspaceKey);
    if (existing == null) return false;
    final list = [
      for (final b in existing)
        if (b.id != boardId) b,
    ];
    _kv.setItem(_key(workspaceKey),
        jsonEncode({'boards': [for (final b in list) b.toJson()]}));
    return true;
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
