import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

/// Original WorkspaceHeaderMobileControls: four floating circular ghost
/// buttons (44px). Leading pair: sidebar toggle, terminal toggle. Trailing
/// pair: new task, side pane toggle (Ahmed's confirmed set, 11:50). Flat (no blur): the glass budget stays
/// with whatever screen owns a ReevGlassHeader.
class MobileHeaderControls extends StatelessWidget {
  const MobileHeaderControls({
    super.key,
    required this.sidebarOpen,
    required this.sidePaneOpen,
    required this.onToggleSidebar,
    required this.onNewTask,
    required this.onToggleSidePane,
    required this.onToggleTerminal,
    this.terminalOpen = false,
    this.onShare,
  });

  /// Session-scoped share action (delta-41); null hides the button.
  final VoidCallback? onShare;
  final bool sidebarOpen, sidePaneOpen;
  final VoidCallback onToggleSidebar,
      onNewTask,
      onToggleSidePane,
      onToggleTerminal;

  /// Terminal dock open (button shows pressed).
  final bool terminalOpen;

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final top = MediaQuery.viewPaddingOf(context).top;
    return Stack(children: [
      // Readability scrim: session content scrolls under these floating
      // controls; fade it out behind them (no blur, per the glass budget).
      if (Theme.of(context).brightness != Brightness.dark)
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
      // Video-measured geometry (pt): ring centres x 29.3 / 73.6 and, from the
      // end edge, 31.1 / 75.4 (glyph margins 21.7 / 23.6, 44.3 pitch), centre y
      // 64.1 under a ~36pt status bar. Hit boxes are 44.3 x 48 (adjacent rings
      // leave no room for 48 wide).
      PositionedDirectional(
        top: top + 4,
        start: 7.15,
        end: 9,
        child: Row(children: [
          _Btn(
            k: 'sidebar',
            glyph: _Glyph.sidebar,
            label: r.workspaceSidebarToggleSidebar,
            onTap: onToggleSidebar,
            pressed: sidebarOpen,
          ),
          _Btn(
              k: 'newTask',
              glyph: _Glyph.chatPlus,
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
            k: 'terminal',
            glyph: _Glyph.terminal,
            label: r.quickPickCommandToggleTerminal,
            onTap: onToggleTerminal,
            pressed: terminalOpen,
          ),
          _Btn(
            k: 'sidePane',
            glyph: _Glyph.sidePane,
            label: sidePaneOpen ? r.sidePaneCollapse : r.sidePaneExpand,
            onTap: onToggleSidePane,
            pressed: sidePaneOpen,
          ),
        ]),
      ),
    ]);
  }
}

enum _Glyph { sidebar, sidePane, chatPlus, terminal }

/// 15pt outline glyphs from the old app (rounded-square panel with an arrow,
/// chat bubble with a plus, terminal prompt), stroke 1.6.
class _GlyphPainter extends CustomPainter {
  _GlyphPainter(this.glyph, this.color, this.flip);
  final _Glyph glyph;
  final Color color;
  final bool flip;
  @override
  void paint(Canvas c, Size z) {
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.5
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    if (flip) {
      c.translate(z.width, 0);
      c.scale(-1, 1);
    }
    final w = z.width, h = z.height;
    final box = RRect.fromRectAndRadius(
        Rect.fromLTWH(0.8, 0.8, w - 1.6, h - 1.6), const Radius.circular(4));
    switch (glyph) {
      case _Glyph.sidebar: // panel on the left, arrow pointing right
        c.drawRRect(box, p);
        c.drawLine(Offset(w * 0.36, 0.8), Offset(w * 0.36, h - 0.8), p);
        c.drawPath(
            Path()
              ..moveTo(w * 0.55, h * 0.36)
              ..lineTo(w * 0.7, h * 0.5)
              ..lineTo(w * 0.55, h * 0.64),
            p);
      case _Glyph.sidePane: // panel on the right, arrow pointing left
        c.drawRRect(box, p);
        c.drawLine(Offset(w * 0.64, 0.8), Offset(w * 0.64, h - 0.8), p);
        c.drawPath(
            Path()
              ..moveTo(w * 0.45, h * 0.36)
              ..lineTo(w * 0.3, h * 0.5)
              ..lineTo(w * 0.45, h * 0.64),
            p);
      case _Glyph.terminal:
        c.drawRRect(box, p);
        c.drawPath(
            Path()
              ..moveTo(w * 0.27, h * 0.34)
              ..lineTo(w * 0.42, h * 0.46)
              ..lineTo(w * 0.27, h * 0.58),
            p);
        c.drawLine(Offset(w * 0.5, h * 0.68), Offset(w * 0.74, h * 0.68), p);
      case _Glyph.chatPlus:
        final bubble = Path()
          ..addOval(Rect.fromCircle(
              center: Offset(w / 2, h / 2 - 0.3), radius: w / 2 - 0.9))
          ..moveTo(w * 0.2, h * 0.78)
          ..lineTo(w * 0.1, h - 0.8)
          ..lineTo(w * 0.34, h * 0.9);
        c.drawPath(bubble, p);
        c.drawLine(Offset(w / 2, h * 0.3), Offset(w / 2, h * 0.7), p);
        c.drawLine(Offset(w * 0.3, h / 2), Offset(w * 0.7, h / 2), p);
    }
  }

  @override
  bool shouldRepaint(_GlyphPainter o) =>
      o.glyph != glyph || o.color != color || o.flip != flip;
}

class _Btn extends StatelessWidget {
  const _Btn(
      {required this.k,
      this.icon,
      this.glyph,
      required this.label,
      required this.onTap,
      this.pressed,
      this.panelAtStart,
      this.badge = 0});
  final String k;
  final IconData? icon;
  final _Glyph? glyph;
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
        // Original capture: a flat, faint 43pt ring around a 15pt outline
        // glyph. 44.3 x 48 hit area.
        child: SizedBox(
          width: 44.3,
          height: 48,
          child: Center(
            child: Container(
              width: 43,
              height: 43,
              alignment: Alignment.center,
              // Video frames: a filled disc (#141416 on black), no rim.
              decoration: Theme.of(context).brightness == Brightness.dark
                  ? const BoxDecoration(
                      shape: BoxShape.circle, color: Color(0xFF141416))
                  : BoxDecoration(
                      shape: BoxShape.circle,
                      border: Border.all(color: glass.surfaceBorder)),
              child: glyph != null
                  ? CustomPaint(
                      size: const Size(15.1, 15.1),
                      painter: _GlyphPainter(
                          glyph!,
                          pressed == true
                              ? colors.foreground
                              : (Theme.of(context).brightness ==
                                      Brightness.dark
                                  ? const Color(0xFFA8A8A8)
                                  : colors.foreground),
                          (glyph == _Glyph.sidebar || glyph == _Glyph.sidePane)
                              ? rtl
                              : false),
                    )
                  : Icon(icon, size: 18, color: colors.foreground),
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
