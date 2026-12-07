// The list is ordered by a real model, not by whatever order the index happened
// to hand over: reference TaskList.tsx:36 @82a618d4,64 has sortBy manual|created|updated
// with manual as the default. Manual is the index order (what a drag rewrites);
// the other two read the row's own timestamps. Pinned rows stay a section above
// the rest in every mode, and a row with no timestamp sorts last rather than
// pretending to be oldest.
import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/sidebar.dart';
import 'package:reev_app/sidebar/sidebar_sort.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';

SidebarTask t(String id, {int? created, int? updated, bool pinned = false}) =>
    SidebarTask(
        id: id,
        title: id,
        pinned: pinned,
        createdAtMs: created,
        updatedAtMs: updated);

void main() {
  final rows = [
    t('a', created: 100, updated: 900),
    t('b', created: 300, updated: 200),
    t('c', created: 200, updated: 500),
  ];

  test('manual keeps the order it was given', () {
    expect(sortSidebarTasks(rows, SidebarSort.manual).map((r) => r.id),
        ['a', 'b', 'c']);
  });

  test('created is newest first', () {
    expect(sortSidebarTasks(rows, SidebarSort.created).map((r) => r.id),
        ['b', 'c', 'a']);
  });

  test('updated is newest activity first', () {
    expect(sortSidebarTasks(rows, SidebarSort.updated).map((r) => r.id),
        ['a', 'c', 'b']);
  });

  test('pinned stays first in every mode', () {
    final mixed = [
      t('a', created: 100, updated: 100),
      t('p', created: 50, updated: 50, pinned: true),
      t('c', created: 900, updated: 900),
    ];
    for (final s in SidebarSort.values) {
      expect(sortSidebarTasks(mixed, s).first.id, 'p', reason: s.name);
    }
  });

  testWidgets('the list builder honours the mode it is given', (t) async {
    // The sort is applied where the rows are built, not in the widget that
    // draws them (reference TaskList.tsx:321 @82a618d4), so this is the seam that
    // matters: the same summaries in index order, two modes, two orders.
    late BuildContext ctx;
    await t.pumpWidget(MaterialApp(
      localizationsDelegates: const [
        ...ReevL10n.localizationsDelegates,
      ],
      supportedLocales: const [Locale('en'), Locale('ar')],
      home: Builder(builder: (c) {
        ctx = c;
        return const SizedBox();
      }),
    ));
    final summaries = [
      {'sessionId': 'a', 'title': 'a', 'createdAt': 100, 'lastActivityAt': 100},
      {'sessionId': 'b', 'title': 'b', 'createdAt': 900, 'lastActivityAt': 900},
    ];
    expect(
        sidebarTasksFromSummaries(summaries, const {}, ctx,
                sort: SidebarSort.created)
            .map((r) => r.id),
        ['b', 'a']);
    expect(
        sidebarTasksFromSummaries(summaries, const {}, ctx,
                sort: SidebarSort.manual)
            .map((r) => r.id),
        ['a', 'b']);
  });

  test('manual follows the stored order the user arranged', () {
    expect(
        sortSidebarTasks(rows, SidebarSort.manual,
                manualOrder: ['c', 'a', 'b'])
            .map((r) => r.id),
        ['c', 'a', 'b']);
  });

  test('a session the stored order has never seen lands on top, newest first',
      () {
    // A sync added `d` (newest) and `e` (older) while the user was arranging.
    // They go above the arranged rows, newest first, and the stored order is
    // not rewritten to absorb them.
    final withNew = [
      ...rows,
      t('d', created: 900, updated: 900),
      t('e', created: 400, updated: 400),
    ];
    expect(
        sortSidebarTasks(withNew, SidebarSort.manual,
                manualOrder: ['b', 'a', 'c'])
            .map((r) => r.id),
        ['d', 'e', 'b', 'a', 'c']);
  });

  test('a drop writes the visible order and keeps hidden rows behind it', () {
    // The user dragged c to the front. d and e had landed on top as unknown and
    // are now visible, so they join the sequence; `arch` is archived and not
    // drawn, so it keeps its old relative position at the end instead of being
    // forgotten.
    expect(
        nextManualOrder(
          visible: ['c', 'd', 'e', 'a', 'b'],
          stored: ['d', 'e', 'a', 'b', 'arch'],
        ),
        ['c', 'd', 'e', 'a', 'b', 'arch']);
  });

  test('unarchiving does not jump a row to the top', () {
    // After that drop, `arch` is in the sequence, so when it comes back it is
    // known and stays behind the arranged rows rather than landing on top.
    final stored = ['c', 'd', 'e', 'a', 'b', 'arch'];
    expect(
        sortSidebarTasks(
                [for (final id in stored) t(id, created: 1, updated: 1)],
                SidebarSort.manual,
                manualOrder: stored)
            .map((r) => r.id),
        stored);
  });

  test('a stored id that is gone is skipped; an unarranged one lands on top',
      () {
    // 'gone' is in the stored order and no longer exists - skipped, no error.
    // 'c' was never arranged, so by the same rule as a new session it sits
    // above the arranged rows rather than being appended.
    expect(
        sortSidebarTasks(rows, SidebarSort.manual,
                manualOrder: ['gone', 'b', 'a'])
            .map((r) => r.id),
        ['c', 'b', 'a']);
  });

  test('a row with no timestamp sorts last, not as the oldest', () {
    final mixed = [
      t('none'),
      t('old', created: 100, updated: 100),
      t('new', created: 900, updated: 900),
    ];
    expect(sortSidebarTasks(mixed, SidebarSort.created).map((r) => r.id),
        ['new', 'old', 'none']);
    expect(sortSidebarTasks(mixed, SidebarSort.updated).map((r) => r.id),
        ['new', 'old', 'none']);
  });
}
