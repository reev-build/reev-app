import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';

/// Original easing for the mobile side pane: cubic-bezier(0.32,0.72,0,1).
const paneCurve = Cubic(0.32, 0.72, 0, 1);
const paneDuration = Duration(milliseconds: 300);

/// Fullscreen state of the pane (original: w-full, backdrop hidden).
final paneFullscreenProvider = StateProvider<bool>((_) => false);

/// 0 (closed) .. 1 (open). Follows the finger while dragging closed so the
/// scrim fades with it (original: backdrop opacity 1 - progress).
final paneProgressProvider = Provider<ValueNotifier<double>>((ref) {
  final n = ValueNotifier<double>(0);
  ref.onDispose(n.dispose);
  return n;
});

/// Right-hand (END edge) preview pane drawer. Pure presentation + gestures;
/// the content comes from the slot.
class SidePaneDrawer extends ConsumerStatefulWidget {
  const SidePaneDrawer({
    super.key,
    required this.open,
    required this.onClose,
    required this.content,
    this.floatingControls = false,
  });
  final bool open;
  final VoidCallback onClose;
  final Widget content;

  /// Original floating fullscreen/close buttons. The default tabbed pane
  /// carries them inside its own header row instead.
  final bool floatingControls;

  @override
  ConsumerState<SidePaneDrawer> createState() => _SidePaneDrawerState();
}

class _SidePaneDrawerState extends ConsumerState<SidePaneDrawer>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c;
  double _w = 1;
  bool _dragging = false;

  @override
  void initState() {
    super.initState();
    _c = AnimationController(vsync: this, duration: paneDuration)
      ..addListener(_publish);
    if (widget.open) _c.value = 1;
  }

  void _publish() => ref.read(paneProgressProvider).value = _c.value;

  @override
  void didUpdateWidget(SidePaneDrawer old) {
    super.didUpdateWidget(old);
    if (old.open != widget.open && !_dragging) _animate(widget.open);
    if (old.open && !widget.open) {
      Future.microtask(() {
        if (mounted) ref.read(paneFullscreenProvider.notifier).state = false;
      });
    }
  }

  void _animate(bool open, {Duration? d, Curve curve = paneCurve}) {
    final reduce = MediaQuery.disableAnimationsOf(context);
    final dur = reduce ? Duration.zero : (d ?? paneDuration);
    _c.animateTo(open ? 1 : 0, duration: dur, curve: curve);
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  // Original SidePaneSwipe: rightward (toward the start-opposite edge) drag
  // moves the drawer live; closes past 35% of width or 0.45px/ms.
  void _dragUpdate(DragUpdateDetails d, bool rtl) {
    final toClose = rtl ? -d.delta.dx : d.delta.dx;
    _dragging = true;
    _c.value = (_c.value - toClose / _w).clamp(0.0, 1.0);
  }

  void _dragEnd(DragEndDetails d, bool rtl) {
    final v = (rtl ? -d.velocity.pixelsPerSecond.dx : d.velocity.pixelsPerSecond.dx) / 1000;
    _dragging = false;
    final close = v > 0.45 || _c.value < 0.65;
    if (close) {
      widget.onClose();
      if (!widget.open) _animate(false);
    } else {
      _animate(true, d: const Duration(milliseconds: 200), curve: Curves.easeOut);
    }
  }

  @override
  Widget build(BuildContext context) {
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final full = ref.watch(paneFullscreenProvider);
    final width = MediaQuery.sizeOf(context).width;
    _w = full ? width : (width * 0.88).clamp(0.0, 448.0);
    final colors = context.colors;
    final r = context.r;
    return PositionedDirectional(
      top: 0,
      bottom: 0,
      end: 0,
      width: _w,
      child: AnimatedBuilder(
        animation: _c,
        builder: (context, child) => ExcludeSemantics(
          excluding: _c.value == 0,
          child: IgnorePointer(
            ignoring: _c.value == 0,
            child: FractionalTranslation(
              translation: Offset((1 - _c.value) * 1.02 * (rtl ? -1 : 1), 0),
              child: child,
            ),
          ),
        ),
        child: RepaintBoundary(
         child: GestureDetector(
          behavior: HitTestBehavior.translucent,
          onHorizontalDragUpdate: (d) => _dragUpdate(d, rtl),
          onHorizontalDragEnd: (d) => _dragEnd(d, rtl),
          child: Semantics(
            label: ScreensL10n.of(context).sidePaneSemantics,
            onDismiss: widget.onClose, // swipe-to-close has no assistive-tech equivalent otherwise
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: colors.background,
                border: BorderDirectional(
                    start: BorderSide(color: colors.border)),
                boxShadow: const [
                  BoxShadow(color: Color(0x33000000), blurRadius: 24),
                ],
              ),
              child: Stack(children: [
                SafeArea(
                  child: widget.open || _c.value > 0
                      ? widget.content
                      : const SizedBox.shrink(),
                ),
                if (widget.floatingControls)
                PositionedDirectional(
                  top: MediaQuery.viewPaddingOf(context).top,
                  end: 2,
                  child: Row(mainAxisSize: MainAxisSize.min, children: [
                    PaneRoundButton(
                      k: 'paneFullscreen',
                      icon: full ? Icons.close_fullscreen : Icons.open_in_full,
                      label: full ? r.sidePaneCollapse : r.sidePaneExpand,
                      onTap: () => ref
                          .read(paneFullscreenProvider.notifier)
                          .state = !full,
                    ),
                    PaneRoundButton(
                      k: 'paneClose',
                      icon: Icons.close,
                      label: r.sidePaneCollapse,
                      onTap: widget.onClose,
                    ),
                  ]),
                ),
              ]),
            ),
          ),
        ),
       ),
      ),
    );
  }
}

/// 32px visible round button, 44px hit area (original: 32px, border,
/// bg-background/75, backdrop-blur-md; blur dropped per the blur budget, so
/// it uses the glass underlay alpha instead).
class PaneRoundButton extends StatelessWidget {
  const PaneRoundButton(
      {super.key,
      required this.k,
      required this.icon,
      required this.label,
      required this.onTap});
  final String k, label;
  final IconData icon;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      child: GestureDetector(
        key: Key('pane-$k'),
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: SizedBox(
          width: 48,
          height: 48,
          child: Center(
            child: Container(
              width: 32,
              height: 32,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: colors.background.withValues(alpha: 0.75),
                border: Border.all(color: colors.border),
              ),
              child: Icon(icon, size: 16, color: colors.foreground),
            ),
          ),
        ),
      ),
    );
  }
}
