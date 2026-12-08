import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/whiteboard_store.dart';
import 'package:reev_state/reev_state.dart';

/// The whiteboard store lives on the device, so a store that will not decode
/// is the only copy the user has. It must not read back as "no boards": the
/// write path reads through the same function, and "no boards" plus one new
/// board is a store of exactly one board - every other board in it lost.
void main() {
  const corrupt = '{"boards": [ this is not json';
  const key = 'whiteboards:w1';
  const board = WhiteboardBoard(id: 'b1', name: 'Sketch', updatedAt: 10);

  test('a store that will not decode is not an empty store', () {
    final kv = MemoryKvStore()..setItem(key, corrupt);
    final store = WhiteboardStore(kv);
    expect(store.readBoards('w1'), isNull,
        reason: 'null is "nobody could read this"; the empty list is a claim');
    // What the display path draws is still nothing to show - but it is not the
    // same value the write path acts on.
    expect(store.boards('w1'), isEmpty);
  });

  test('a write refuses rather than replacing a store it could not read', () {
    final kv = MemoryKvStore()..setItem(key, corrupt);
    final store = WhiteboardStore(kv);
    expect(store.putBoard('w1', board), isFalse);
    expect(kv.getItem(key), corrupt, reason: 'the bytes on the device are untouched');
    expect(store.removeBoard('w1', 'b1'), isFalse);
    expect(kv.getItem(key), corrupt);
  });

  test('a store that was read and holds nothing still takes a write', () {
    final kv = MemoryKvStore();
    final store = WhiteboardStore(kv);
    expect(store.readBoards('w1'), isEmpty);
    expect(store.putBoard('w1', board), isTrue);
    expect(store.boards('w1').single.id, 'b1');
    expect(store.removeBoard('w1', 'b1'), isTrue);
    expect(store.boards('w1'), isEmpty);
  });
}
