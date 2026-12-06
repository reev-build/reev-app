// "Custom" has to mean something. The stored sequence is the order a drag
// writes, and manual mode must read it: without this wiring the mode is the
// index order under a different name, which is a lie the label tells.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/sidebar_sort.dart';

SidebarTask t(String id, {int? created}) =>
    SidebarTask(id: id, title: id, createdAtMs: created);

void main() {
  final rows = [t('a', created: 100), t('b', created: 300), t('c', created: 200)];

  test('manual mode reads the stored order, not the index order', () {
    expect(
        sortSidebarTasks(rows, SidebarSort.manual,
                manualOrder: const ['c', 'a', 'b'])
            .map((r) => r.id),
        ['c', 'a', 'b']);
  });

  test('a stored id that is not on screen is skipped, not invented', () {
    // 'gone' has left the list: it is dropped from the sequence. 'c' was never
    // in it, so it is unknown and lands on top - the same rule as a session
    // that arrived from a sync, not a special case for a stale id.
    expect(
        sortSidebarTasks(rows, SidebarSort.manual,
                manualOrder: const ['gone', 'b', 'a'])
            .map((r) => r.id),
        ['c', 'b', 'a']);
  });

  test('a row the stored order has never seen lands on top, newest first', () {
    final withNew = [...rows, t('new', created: 900)];
    expect(
        sortSidebarTasks(withNew, SidebarSort.manual,
                manualOrder: const ['c', 'a', 'b'])
            .map((r) => r.id),
        ['new', 'c', 'a', 'b']);
  });

  test('the other modes ignore the stored order', () {
    expect(
        sortSidebarTasks(rows, SidebarSort.created,
                manualOrder: const ['c', 'a', 'b'])
            .map((r) => r.id),
        ['b', 'c', 'a']);
  });

  group('reorderVisible', () {
    final visible = ['a', 'b', 'c', 'd'];

    test('a row dropped on another takes that row\'s place', () {
      // Downwards: a lands where c was, so c and b move up.
      expect(reorderVisible(visible: visible, moved: 'a', target: 'c'),
          ['b', 'a', 'c', 'd']);
      // Upwards: d lands where a was.
      expect(reorderVisible(visible: visible, moved: 'd', target: 'a'),
          ['d', 'a', 'b', 'c']);
    });

    test('dropping a row on itself changes nothing', () {
      expect(reorderVisible(visible: visible, moved: 'b', target: 'b'), visible);
    });

    test('a row or target that is not visible leaves the order alone', () {
      expect(reorderVisible(visible: visible, moved: 'zz', target: 'a'), visible);
      expect(reorderVisible(visible: visible, moved: 'a', target: 'zz'), visible);
    });

    test('the result is a full sequence the write-back can consume', () {
      final after = reorderVisible(visible: visible, moved: 'c', target: 'a');
      expect(nextManualOrder(visible: after, stored: const ['d', 'hidden']),
          ['c', 'a', 'b', 'd', 'hidden']);
    });
  });
}
