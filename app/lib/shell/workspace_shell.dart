import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart';

import '../l10n/app_localization.dart';
import '../router.dart';
import 'mention_hub.dart';
import 'session_restore.dart';
import 'app_state.dart';
import 'side_pane_drawer.dart';
import 'side_pane_tabs.dart';
import 'mobile_header.dart';
import 'plugins/plugins_hub.dart';
import '../sidebar/connected_sidebar.dart';
import 'services.dart';
import 'slots.dart';
import 'client_actions.dart';
import 'notifications_center.dart';
import 'share_hub.dart';
import 'share_intake.dart';
import 'share_sheet.dart';
import '../screens/active_composer_base.dart';

/// Share action for session routes when the hub can publish (delta-41).
/// Computed in build (not a provider) so navigation always re-evaluates.
VoidCallback? _shareAction(WidgetRef ref, String path) {
  final m = RegExp(r'^/session/(.+)$').firstMatch(path);
  if (m == null) return null;
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  if (ws == null) return null;
  final sessionId = Uri.decodeComponent(m.group(1)!);
  final caps = ref.watch(shareProvider((ws, sessionId))).capabilities;
  if (caps?.publish != true) return null;
  return () {
    final c = rootKey.currentContext;
    if (c != null) showShareSheet(c, ws, sessionId);
  };
}

/// Bell badge: pending interventions for the active workspace.
final _notificationCountProvider = Provider<int>((ref) {
  final ws = ref.watch(activeComposerBaseProvider)?.workspace;
  if (ws == null) return 0;
  return ref.watch(notificationsCountProvider(ws));
});

/// Mobile workspace shell (original WebRemoteControlMobileShell): no tab bar.
/// Body = routed screen; floating circular header controls on top; sidebar
/// slides in from the start edge, side pane from the end edge; terminal docks
/// at the bottom. Overlays share one scrim.
class WorkspaceShell extends ConsumerWidget {
  const WorkspaceShell({super.key, required this.child, required this.path});
  final Widget child;
  final String path;

  static const sidebarWidth = 300.0;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Opens/primes the plugin pane when tool results carry MCP-app UIs.
    ref.watch(pluginToolResultListenerProvider);
    ref.watch(clientActionBroadcastListenerProvider); // delta-39 async opens
    ref.watch(hubSlashCatalogBootstrapProvider); // kick B4/B2 catalog fetch
    final chrome = ref.watch(chromeProvider);
    final n = ref.read(chromeProvider.notifier);
    final slots = ReevSlotsScope.of(context);
    final reduce = MediaQuery.disableAnimationsOf(context);
    final dur = reduce ? Duration.zero : const Duration(milliseconds: 220);
    final width = MediaQuery.sizeOf(context).width;
    final panelW = (width * 0.86).clamp(0.0, sidebarWidth + 60);
    // Original: side pane drawer is w-[min(88vw,28rem)].
    final paneW = (width * 0.88).clamp(0.0, 448.0);
    final colors = context.colors;
    final r = context.r;
    final progress = ref.watch(paneProgressProvider);
    final anyOverlay = chrome.sidebar || chrome.sidePane;
    // Floating home controls only on the home route: every pushed route
    // (settings, subagents, sign-in, review, session, diff) owns its own
    // header; overlaying the home buttons there buries their titles
    // (emulator finding on /subagents).
    final showControls = path == Routes.home;

    Widget panel(bool open, bool start, WidgetBuilder? b, String semantic,
            {double? w}) =>
        PositionedDirectional(
          top: 0,
          bottom: 0,
          start: start ? 0 : null,
          end: start ? null : 0,
          width: w ?? panelW,
          child: ExcludeSemantics(
            excluding: !open,
            child: IgnorePointer(
              ignoring: !open,
              child: AnimatedSlide(
                duration: dur,
                curve: Curves.easeOutCubic,
                offset: open ? Offset.zero : Offset(start ? -1.05 : 1.05, 0)
                    .scale(Directionality.of(context) == TextDirection.rtl
                        ? -1
                        : 1,
                        1),
                child: Semantics(
                  container: true,
                  label: semantic,
                  child: ColoredBox(
                    color: colors.background,
                    child: SafeArea(
                      child: open
                          ? (b?.call(context) ?? const SizedBox.shrink())
                          : const SizedBox.shrink(),
                    ),
                  ),
                ),
              ),
            ),
          ),
        );

    final rtl = Directionality.of(context) == TextDirection.rtl;
    final scaffold = Scaffold(
      resizeToAvoidBottomInset: false,
      backgroundColor: colors.background,
      body: Stack(children: [
        Positioned.fill(child: child),
        if (ref.watch(sessionRestoreProvider).status ==
            SessionRestoreStatus.reauthRequired)
          PositionedDirectional(
            top: MediaQuery.paddingOf(context).top + 56,
            start: 12,
            end: 12,
            child: ReevBanner(
              kind: ReevBannerKind.warning,
              title: r.loginExpiredTitle,
              message: r.loginExpiredDescription,
              action: TextButton(
                onPressed: () {
                  ref.read(sessionRestoreProvider.notifier).dismiss();
                  context.push(Routes.signInChatGpt);
                },
                child: Text(r.loginExpiredAction),
              ),
              onDismiss: () =>
                  ref.read(sessionRestoreProvider.notifier).dismiss(),
              dismissTooltip: r.chatElicitationDismiss,
            ),
          ),
        if (showControls)
          MobileHeaderControls(
            sidebarOpen: chrome.sidebar,
            sidePaneOpen: chrome.sidePane,
            onToggleSidebar: n.toggleSidebar,
            onNewTask: () {
              n.closeOverlays();
              // These controls render only on home (showControls), so
              // go(Routes.home) was a no-op here: reset the draft composer
              // in place instead - clear the persisted draft text (keeping
              // the mode/model selection), prewarm a fresh draft session and
              // re-key HomeScreen so the composer rebuilds from it.
              final base = ref.read(activeComposerBaseProvider);
              if (base != null) {
                ref.read(composerDraftProvider(base.scope).notifier).update(
                    (d) => ComposerDraft(
                        text: '',
                        projectId: d.projectId,
                        taskGroupId: d.taskGroupId,
                        mode: d.mode,
                        planEnabled: d.planEnabled,
                        modelSelection: d.modelSelection));
                ref.invalidate(draftSessionProvider);
                ref.read(homeDraftResetProvider.notifier).state++;
              }
            },
            onToggleTerminal: n.toggleTerminal,
            terminalOpen: chrome.terminal,
            onShare: _shareAction(ref, path),
            onToggleSidePane: n.toggleSidePane,
          ),
        if (chrome.terminal)
          PositionedDirectional(
            start: 0,
            end: 0,
            bottom: 0,
            height: MediaQuery.sizeOf(context).height * 0.4,
            child: ColoredBox(
              color: colors.background,
              child: slots.terminal?.call(context) ?? const SizedBox.shrink(),
            ),
          ),
        Positioned.fill(
          child: IgnorePointer(
            ignoring: !anyOverlay,
            child: GestureDetector(
              onTap: n.closeOverlays,
              child: !chrome.sidebar
                  // Pane scrim: bg-background/60, no blur, follows the drag.
                  ? ValueListenableBuilder<double>(
                      valueListenable: progress,
                      builder: (_, p, _) => Opacity(
                        opacity: ref.watch(paneFullscreenProvider) ? 0 : p,
                        child: ColoredBox(
                            color: colors.background.withValues(alpha: 0.6)),
                      ),
                    )
                  : AnimatedOpacity(
                      duration: dur,
                      opacity: anyOverlay ? 1 : 0,
                      child: const ColoredBox(color: Color(0x66000000)),
                    ),
            ),
          ),
        ),
        panel(chrome.sidebar, true,
            slots.sidebar ?? (_) => const ConnectedSidebar(),
            r.workspaceSidebarToggleSidebar),
        SidePaneDrawer(
          open: chrome.sidePane,
          onClose: n.closeOverlays,
          floatingControls: slots.sidePane != null,
          content: slots.sidePane?.call(context) ?? const WorkspaceSidePane(),
        ),
      ]),
    );

    // Android Back closes an open overlay (sidebar / side pane / terminal)
    // instead of exiting the app.
    final guarded = PopScope(
      canPop: !anyOverlay && !chrome.terminal,
      onPopInvokedWithResult: (didPop, _) {
        if (didPop) return;
        if (anyOverlay) {
          n.closeOverlays();
        } else {
          n.toggleTerminal();
        }
      },
      child: scaffold,
    );

    return PaneSwipe(
      rtl: rtl,
      paneOpen: chrome.sidePane,
      sidebarOpen: chrome.sidebar,
      paneWidth: paneW,
      onOpen: n.toggleSidePane,
      onClose: n.toggleSidePane,
      // Share-sheet intake: takes a share that launched the app before the
      // runtime exists, and lands a live share in the current composer.
      child: ShareIntakeHost(path: path, child: guarded),
    );
  }
}

/// Original useWorkspaceSidebarSwipeNavigation (open) + SidePaneSwipe (close).
/// Open: sidebar closed, touch starts in the top 32% of the screen, swipe
/// toward the END edge (left in LTR as the original; mirrored in RTL), travel
/// >56px or velocity >0.5px/ms. Close: swipe toward the START edge, >35% of
/// the pane width or velocity >0.45px/ms. Axis lock 10-12px, horizontal
/// dominance 1.3-1.4. Raw pointers: never competes with scrollables.
class PaneSwipe extends StatefulWidget {
  const PaneSwipe(
      {super.key,
      required this.child,
      required this.rtl,
      required this.paneOpen,
      required this.sidebarOpen,
      required this.paneWidth,
      required this.onOpen,
      required this.onClose});
  final Widget child;
  final bool rtl, paneOpen, sidebarOpen;
  final double paneWidth;
  final VoidCallback onOpen, onClose;
  @override
  State<PaneSwipe> createState() => _PaneSwipeState();
}

class _PaneSwipeState extends State<PaneSwipe> {
  int? _id;
  Offset _start = Offset.zero, _last = Offset.zero;
  Duration _lastT = Duration.zero;
  double _v = 0; // px/ms, signed toward END edge (+)
  bool _locked = false, _dead = false, _topZone = false;

  int get _endSign => widget.rtl ? 1 : -1; // physical dx sign toward END

  void _down(PointerDownEvent e) {
    if (_id != null) {
      _dead = true;
      return;
    }
    _id = e.pointer;
    _start = _last = e.position;
    _lastT = e.timeStamp;
    _v = 0;
    _locked = _dead = false;
    final h = MediaQuery.sizeOf(context).height;
    _topZone = e.position.dy <= h * 0.32;
    // Close is handled live by the drawer itself.
    if (widget.paneOpen || widget.sidebarOpen || !_topZone) _dead = true;
  }

  void _move(PointerMoveEvent e) {
    if (e.pointer != _id || _dead) return;
    final d = e.position - _start;
    if (!_locked) {
      if (d.dx.abs() < 10 && d.dy.abs() < 10) return;
      if (d.dx.abs() <= d.dy.abs() * 1.3) {
        _dead = true;
        return;
      }
      _locked = true;
    }
    final dt = (e.timeStamp - _lastT).inMicroseconds / 1000;
    if (dt > 0) {
      _v = (e.position.dx - _last.dx) * _endSign / dt;
      _last = e.position;
      _lastT = e.timeStamp;
    }
  }

  void _up(PointerEvent e) {
    if (e.pointer != _id) return;
    final ok = _locked && !_dead && e is PointerUpEvent;
    final toEnd = (e.position.dx - _start.dx) * _endSign; // + toward END
    _id = null;
    if (!ok) return;
    if (_v > 0.5 || toEnd > 56) widget.onOpen();
  }

  @override
  Widget build(BuildContext context) => Listener(
        behavior: HitTestBehavior.translucent,
        onPointerDown: _down,
        onPointerMove: _move,
        onPointerUp: _up,
        onPointerCancel: _up,
        child: widget.child,
      );
}
