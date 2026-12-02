import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

/// Original WorkspaceHeaderMobileControls: four floating circular ghost
/// buttons (44px). Leading pair: sidebar toggle, new task. Trailing pair:
/// terminal toggle, side pane toggle. Flat (no blur): the glass budget stays
/// with whatever screen owns a ReevGlassHeader.
class MobileHeaderControls extends StatelessWidget {
  const MobileHeaderControls({
    super.key,
    required this.sidebarOpen,
    required this.sidePaneOpen,
    required this.onToggleSidebar,
    required this.onNewTask,
    required this.onToggleSidePane,
    required this.onOpenNotifications,
    this.notificationCount = 0,
    this.onShare,
  });

  /// Session-scoped share action (delta-41); null hides the button.
  final VoidCallback? onShare;
  final bool sidebarOpen, sidePaneOpen;
  final VoidCallback onToggleSidebar,
      onNewTask,
      onToggleSidePane,
      onOpenNotifications;

  /// Pending-intervention count badged on the bell (0 = no badge).
  final int notificationCount;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final top = MediaQuery.viewPaddingOf(context).top;
    return Stack(children: [
      // Readability scrim: session content scrolls under these floating
      // controls; fade it out behind them (no blur, per the glass budget).
      PositionedDirectional(
        top: 0,
        start: 0,
        end: 0,
        height: top + 60,
        child: IgnorePointer(
          child: DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  context.colors.background.withValues(alpha: 0.92),
                  context.colors.background.withValues(alpha: 0.0),
                ],
              ),
            ),
          ),
        ),
      ),
      PositionedDirectional(
      top: top + 4,
      start: 8,
      end: 8,
      child: Row(children: [
        _Btn(
          k: 'sidebar',
          // Directional icons: panel on the start edge mirrors in RTL.
          icon: sidebarOpen ? Icons.view_sidebar : Icons.view_sidebar_outlined,
          panelAtStart: true,
          label: r.workspaceSidebarToggleSidebar,
          onTap: onToggleSidebar,
          pressed: sidebarOpen,
        ),
        
        _Btn(
            k: 'newTask',
            icon: Icons.add_comment_outlined,
            label: r.sidebarNewTask,
            onTap: onNewTask),
        const Spacer(),
        if (onShare != null)
          _Btn(
            k: 'share',
            icon: Icons.ios_share,
            label: r.conversationShareTrigger,
            onTap: onShare!,
          ),
        _Btn(
          k: 'notifications',
          icon: notificationCount > 0
              ? Icons.notifications_active_outlined
              : Icons.notifications_none,
          label: r.browserPermissionNotifications,
          onTap: onOpenNotifications,
          badge: notificationCount,
        ),
        _Btn(
          k: 'sidePane',
          icon: sidePaneOpen ? Icons.view_sidebar : Icons.view_sidebar_outlined,
          panelAtStart: false,
          label: sidePaneOpen ? r.sidePaneCollapse : r.sidePaneExpand,
          onTap: onToggleSidePane,
          pressed: sidePaneOpen,
        ),
      ]),
      ),
    ]);
  }
}

class _Btn extends StatelessWidget {
  const _Btn(
      {required this.k,
      required this.icon,
      required this.label,
      required this.onTap,
      this.pressed,
      this.panelAtStart,
      this.badge = 0});
  final String k;
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final bool? pressed;

  /// Count badge dot at the top-end corner (0 = hidden).
  final int badge;
  // Material's view_sidebar has the panel on the right in LTR.
  final bool? panelAtStart;
  @override
  Widget build(BuildContext context) {
    final glass = context.glass;
    final colors = context.colors;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    // Glyph panel sits on the right in LTR; put it on the start edge for the
    // sidebar button and the end edge for the side pane button, in any locale.
    final mirror = panelAtStart == null ? false : (panelAtStart! != rtl);
    final core = Semantics(
      button: true,
      toggled: pressed,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      child: GestureDetector(
        key: ValueKey('hdr.$k'),
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        // Matches the original capture: 44x44 circles (visual), 48x48 hit
        // areas (Android a11y minimum), y=4.
        child: SizedBox(
          width: 48,
          height: 48,
          child: Center(
            child: Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: glass.surfaceTint,
                border: Border.all(color: glass.surfaceBorder),
              ),
              child: Transform.flip(
                flipX: mirror,
                child: Icon(icon, size: 20, color: colors.foreground),
              ),
            ),
          ),
        ),
      ),
    );
    if (badge <= 0) return core;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        core,
        PositionedDirectional(
          top: 2,
          end: 2,
          child: IgnorePointer(
            child: Container(
              constraints: const BoxConstraints(minWidth: 18, minHeight: 18),
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 4),
              decoration: BoxDecoration(
                color: colors.destructive,
                borderRadius: BorderRadius.circular(9),
              ),
              child: Center(
                widthFactor: 1,
                child: Text(
                  badge > 99 ? '99+' : '$badge',
                  textDirection: TextDirection.ltr,
                  style: context.typography.xs.copyWith(
                      color: colors.destructiveForeground,
                      fontWeight: FontWeight.w600),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
