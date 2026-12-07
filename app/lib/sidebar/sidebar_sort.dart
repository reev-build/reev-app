import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_state/reev_state.dart' hide Row;

import 'sidebar.dart';

/// How the task list is ordered (reference TaskList.tsx:36,64 @82a618d4:
/// `sortBy: "manual" | "created" | "updated"`, manual by default, applied where
/// the rows are built rather than in the widget that draws them).
///
/// Manual means "the order the index gave us", which is the order a drag
/// rewrites; created and updated are read off the row's own timestamps. The
/// control that sets this lives outside the list, like the reference's, so
/// there is exactly one owner of the order.
enum SidebarSort { manual, created, updated }

const _sidebarSortPref = 'reev.sidebar-sort';

/// Persisted, so the choice survives a restart. Missing or unknown -> manual,
/// which is the old behaviour.
final sidebarSortProvider = StateProvider<SidebarSort>((ref) {
  final raw = ref.read(prefsRepositoryProvider).getString(_sidebarSortPref);
  return SidebarSort.values.firstWhere((v) => v.name == raw,
      orElse: () => SidebarSort.manual);
});

void setSidebarSort(WidgetRef ref, SidebarSort v) {
  ref.read(prefsRepositoryProvider).setString(_sidebarSortPref, v.name);
  ref.read(sidebarSortProvider.notifier).state = v;
}

/// Orders rows by [sort]. Pinned rows stay first: pinning is a section, not an
/// ordering, and the reference keeps pinned tasks in their own list above the
/// rest (TaskList-e190be1f.tsx:34, pinnedTasks).
///
/// A row with no timestamp sorts last inside its group rather than pretending
/// to be the oldest or the newest: an absent measurement is not a zero.
/// The stored manual order for one workspace, newest-first list of session ids.
/// Written by a drag; read by the manual mode. Persisted, because an order that
/// only lives in memory is decoration.
const _manualOrderPref = 'reev.sidebar-manual-order';

/// The stored order, as a provider so a drop repaints the list. Reading prefs
/// straight would write the new order and leave the rows where they were,
/// which is the same lie as a control that changes nothing.
final manualOrderProvider =
    StateProvider.family<List<String>, String>((ref, workspaceKey) {
  final raw =
      ref.read(prefsRepositoryProvider).getString('$_manualOrderPref.$workspaceKey') ??
          '';
  return raw.split(',').where((s) => s.isNotEmpty).toList();
});

List<String> manualOrderFor(WidgetRef ref, String workspaceKey) =>
    ref.read(manualOrderProvider(workspaceKey));

void setManualOrder(WidgetRef ref, String workspaceKey, List<String> ids) {
  ref
      .read(prefsRepositoryProvider)
      .setString('$_manualOrderPref.$workspaceKey', ids.join(','));
  ref.read(manualOrderProvider(workspaceKey).notifier).state = ids;
}

/// Manual ordering with the stored sequence applied.
///
/// A session the stored order has never seen - one that appeared from a sync
/// while the user was arranging - lands at the TOP of its group, newest first
/// among the new ones, and the stored sequence is not rewritten to absorb it.
/// That is the rule because the alternative (silently appending it, or
/// renumbering everything) changes an order the user chose without telling
/// them. Ids in the stored order that are no longer present are skipped.
/// The one implementation of the write-back rule, so a drag and any future
/// reorder path cannot disagree about it.
///
/// [visible] is the drawn order after the drop; [stored] is what was persisted
/// before it. The result is every visible id in drawn order, followed by the
/// stored ids that are not visible right now, in their previous relative order.
///
/// Two consequences, both deliberate:
/// - rows that had landed on top as unknown are now part of the sequence, so
///   the next sync cannot put them back above the user's arrangement;
/// - a row that is merely hidden (archived, filtered) keeps its place in the
///   sequence, so unarchiving it does not make it unknown and jump it to the
///   top. That would be the same silent re-sort by a different route.
List<String> nextManualOrder(
    {required List<String> visible, required List<String> stored}) {
  final seen = visible.toSet();
  return [
    ...visible,
    for (final id in stored)
      if (!seen.contains(id)) id,
  ];
}

/// The drawn sequence after a row is dropped on another row.
///
/// The moved row takes the target's place: [a,b,c,d] with a dropped on c gives
/// [b,a,c,d], and d dropped on a gives [d,a,b,c]. A drop on itself, or one
/// whose id is not in the sequence, returns the sequence unchanged rather than
/// guessing a position - a drop that cannot be placed must not reorder by
/// accident.
List<String> reorderVisible(
    {required List<String> visible,
    required String moved,
    required String target}) {
  final from = visible.indexOf(moved), to = visible.indexOf(target);
  if (from < 0 || to < 0 || from == to) return visible;
  final next = [...visible]..removeAt(from);
  next.insert(from < to ? to - 1 : to, moved);
  return next;
}

List<SidebarTask> applyManualOrder(List<SidebarTask> rows, List<String> order) {
  final rank = {for (var i = 0; i < order.length; i++) order[i]: i};
  final known = <SidebarTask>[], unknown = <SidebarTask>[];
  for (final r in rows) {
    (rank.containsKey(r.id) ? known : unknown).add(r);
  }
  known.sort((a, b) => rank[a.id]!.compareTo(rank[b.id]!));
  unknown.sort((a, b) {
    final av = a.createdAtMs, bv = b.createdAtMs;
    if (av == null && bv == null) return 0;
    if (av == null) return 1;
    if (bv == null) return -1;
    return bv.compareTo(av);
  });
  return [...unknown, ...known];
}

List<SidebarTask> sortSidebarTasks(List<SidebarTask> rows, SidebarSort sort,
    {List<String> manualOrder = const []}) {
  int byTime(SidebarTask a, SidebarTask b, int? Function(SidebarTask) read) {
    final av = read(a), bv = read(b);
    if (av == null && bv == null) return 0;
    if (av == null) return 1;
    if (bv == null) return -1;
    return bv.compareTo(av); // newest first
  }

  final ordered = switch (sort) {
    SidebarSort.manual => manualOrder.isEmpty
        ? rows
        : applyManualOrder(rows, manualOrder),
    SidebarSort.created => [...rows]
      ..sort((a, b) => byTime(a, b, (t) => t.createdAtMs)),
    SidebarSort.updated => [...rows]
      ..sort((a, b) => byTime(a, b, (t) => t.updatedAtMs)),
  };
  return [
    ...ordered.where((t) => t.pinned),
    ...ordered.where((t) => !t.pinned),
  ];
}
