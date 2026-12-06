import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' hide Row;

import '../l10n/app_localization.dart';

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

/// The view switcher (reference MobileProjectSidebarHeader:56-79: a menu of
/// radio rows). A bottom sheet on a phone, the same two choices.
Future<void> showSidebarViewSheet({
  required BuildContext context,
  required SidebarView current,
  required ValueChanged<SidebarView> onPick,
}) {
  final colors = context.colors;
  return showModalBottomSheet<void>(
    context: context,
    backgroundColor: colors.menu,
    shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: context.shape.xlRadius.topLeft)),
    builder: (sheetCtx) => SidebarViewSheetBody(
      current: current,
      onPick: (v) {
        Navigator.of(sheetCtx).pop();
        onPick(v);
      },
    ),
  );
}

/// The switcher's rows, on their own: one row per view, a check on the current
/// one. Split out of the modal route so a test can render and capture it as a
/// plain frame (a sheet lives in the Navigator overlay, outside any
/// RepaintBoundary wrapping the page body).
class SidebarViewSheetBody extends StatelessWidget {
  const SidebarViewSheetBody(
      {super.key, required this.current, required this.onPick});
  final SidebarView current;
  final ValueChanged<SidebarView> onPick;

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
          InkWell(
            key: ValueKey('sb.view.${view.name}'),
            onTap: () => onPick(view),
            child: Container(
              constraints: const BoxConstraints(minHeight: 48),
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 16),
              child: Row(children: [
                Icon(icon, size: 20, color: colors.foregroundSubtle),
                const SizedBox(width: 12),
                Expanded(
                    child: Text(label,
                        style: context.typography.base.copyWith(
                            color: colors.foreground,
                            fontWeight: view == current
                                ? FontWeight.w600
                                : FontWeight.w400))),
                if (view == current)
                  Icon(Icons.check, size: 18, color: colors.iconBlue),
              ]),
            ),
          ),
        const SizedBox(height: 6),
      ]),
    );
  }
}
