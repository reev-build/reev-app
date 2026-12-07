import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' hide Row;

import '../l10n/app_localization.dart';
import 'sidebar_sort.dart';

/// Sidebar view (reference ProjectSidebarView). The reference offers three:
/// by project, by group and recently updated. Our app has no task-group
/// surface, so "by group" is not offered - a menu item that switches to
/// nothing is worse than an absent one.
enum SidebarView { projects, recent }

const _sidebarViewPref = 'reev.sidebar-view';

/// Persisted, so the choice survives a restart the way the reference's stored
/// view does. Missing or unknown -> by project, which is the old behaviour.
final sidebarViewProvider = StateProvider<SidebarView>((ref) {
  final raw = ref.read(prefsRepositoryProvider).getString(_sidebarViewPref);
  return raw == SidebarView.recent.name ? SidebarView.recent : SidebarView.projects;
});

void setSidebarView(WidgetRef ref, SidebarView v) {
  ref.read(prefsRepositoryProvider).setString(_sidebarViewPref, v.name);
  ref.read(sidebarViewProvider.notifier).state = v;
}

/// The sidebar's "filter and sort" surface (reference
/// workspaceSidebar.taskViewOptions, "Filter and sort"): the view rows and the
/// sort rows live in one sheet, behind the header's filter button, because the
/// reference has one control there and not two. The sheet only reports picks;
/// the rows are ordered where they are built, so there is exactly one owner of
/// the order.
Future<void> showSidebarViewSheet({
  required BuildContext context,
  required SidebarView current,
  required SidebarSort sort,
  required ValueChanged<SidebarView> onPick,
  required ValueChanged<SidebarSort> onSort,
}) {
  final colors = context.colors;
  return showModalBottomSheet<void>(
    context: context,
    backgroundColor: colors.menu,
    shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: context.shape.xlRadius.topLeft)),
    // The rows are a fixed count inside a sheet that caps at 9/16 of the
    // height: on a 640x360 surface (landscape, or the keyboard up) they
    // overflowed by 81px. The body scrolls inside the route, so the plain
    // frame the shot test renders keeps its natural height.
    builder: (sheetCtx) => SingleChildScrollView(
      child: SidebarViewSheetBody(
        current: current,
        sort: sort,
        onPick: (v) {
          Navigator.of(sheetCtx).pop();
          onPick(v);
        },
        onSort: (v) {
          Navigator.of(sheetCtx).pop();
          onSort(v);
        },
      ),
    ),
  );
}

/// The sheet's rows, on their own: one row per view and per sort, a check on
/// the current one in each group. Split out of the modal route so a test can
/// render and capture it as a plain frame (a sheet lives in the Navigator
/// overlay, outside any RepaintBoundary wrapping the page body).
class SidebarViewSheetBody extends StatelessWidget {
  const SidebarViewSheetBody(
      {super.key,
      required this.current,
      required this.sort,
      required this.onPick,
      required this.onSort});
  final SidebarView current;
  final SidebarSort sort;
  final ValueChanged<SidebarView> onPick;
  final ValueChanged<SidebarSort> onSort;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    return SafeArea(
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        for (final (view, icon, label) in [
          (SidebarView.projects, Icons.folder_outlined, r.projectViewByProject),
          (SidebarView.recent, Icons.schedule, r.projectViewRecentlyUpdated),
        ])
          _SheetRow(
            key: ValueKey('sb.view.${view.name}'),
            icon: icon,
            label: label,
            selected: view == current,
            onTap: () => onPick(view),
          ),
        const SizedBox(height: 6),
        Container(height: 1, color: colors.border),
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(16, 12, 16, 4),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: Text(
              r.workspaceSidebarSortBy,
              style: context.typography.xs.copyWith(
                  color: colors.foregroundSubtle, fontWeight: FontWeight.w500),
            ),
          ),
        ),
        // The catalog's own words for the three orders: Custom is the manual
        // order (the one a drag rewrites), the other two read the row's
        // timestamps. "Custom" rather than "Manual" is Ahmed's word for it.
        for (final (mode, label) in [
          (SidebarSort.manual, r.workspaceSidebarSortByManual),
          (SidebarSort.created, r.workspaceSidebarSortByCreated),
          (SidebarSort.updated, r.workspaceSidebarSortByUpdated),
        ])
          _SheetRow(
            key: ValueKey('sb.sort.${mode.name}'),
            label: label,
            selected: mode == sort,
            onTap: () => onSort(mode),
          ),
        const SizedBox(height: 6),
      ]),
    );
  }
}

/// One chooser row: an optional leading glyph (the view rows carry one, the
/// sort rows do not), the label, and a check when it is the current choice.
class _SheetRow extends StatelessWidget {
  const _SheetRow(
      {super.key,
      this.icon,
      required this.label,
      required this.selected,
      required this.onTap});
  final IconData? icon;
  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return InkWell(
      onTap: onTap,
      child: Container(
        constraints: const BoxConstraints(minHeight: 48),
        padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
        child: Row(children: [
          if (icon != null) ...[
            Icon(icon, size: 20, color: colors.foregroundSubtle),
            const SizedBox(width: 12),
          ],
          // One selection style across the sheet: the check carries it and the
          // label carries no weight change. Bolding only the checked sort row
          // next to a checked-but-plain view row read as a bug, not emphasis.
          Expanded(
              child: Text(label,
                  style: context.typography.base
                      .copyWith(color: colors.foreground))),
          if (selected) Icon(Icons.check, size: 18, color: colors.iconBlue),
        ]),
      ),
    );
  }
}
