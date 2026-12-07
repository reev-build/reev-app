import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../interfaces/controller.dart';
import '../l10n/strings.dart';

/// Optional restyle for [PaneHeader] (all null/false = the default look).
/// Old-app conversation header: flat 43pt rings around 15.1pt glyphs and a
/// regular-weight title grouped with the folder glyph, centred as one unit.
class PaneHeaderStyle {
  const PaneHeaderStyle({
    this.glyphSize,
    this.glyphColor,
    this.flatRingColor,
    this.titleStyle,
    this.centerTitleGroup = false,
    this.circle,
    this.pitch,
  });
  final double? glyphSize;
  final Color? glyphColor;

  /// When set, the ring is a flat filled disc of this colour (no rim, no glass).
  final Color? flatRingColor;
  final TextStyle? titleStyle;
  final bool centerTitleGroup;
  final double? circle;
  final double? pitch;
}

/// Original mobile header: NO bar. Transparent strip with floating round
/// glass buttons on a 44px pitch (sidebar toggle, new task, workspace folder
/// chip, bold truncated session title, terminal, side pane). Visual circle
/// size is configurable ([circle], default 44 per the part-4 refs) and the
/// hit area is always [pitch] (44). Buttons without a host callback are not
/// rendered (R13); the title shows only when non-empty.
class PaneHeader extends StatelessWidget {
  const PaneHeader({
    super.key,
    required this.title,
    required this.host,
    this.busy = false,
    this.circle = 44,
    this.pitch = 44,
    this.style,
  });
  final PaneHeaderStyle? style;
  final String title;
  final SessionPaneHost host;
  final bool busy;
  final double circle;
  final double pitch;

  static const double stripHeight = 52;

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final c = context.colors;
    final st = style;
    final circle = st?.circle ?? this.circle;
    final pitch = st?.pitch ?? this.pitch;
    final gs = st?.glyphSize;
    final gc = st?.glyphColor;
    final flat = st?.flatRingColor;
    final grouped =
        st?.centerTitleGroup == true && host.onOpenWorkspace != null;
    final titleText = Text(title,
        key: const Key('session-title'),
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: st?.titleStyle ??
            TextStyle(
                fontSize: 13,
                fontWeight: FontWeight.w700,
                color: c.foreground));
    // The title names the task and is the rename affordance; it must not
    // navigate. The workspace facts keep their own entry point (the folder
    // button), which is where the reference puts them
    // (WorkspaceHeaderSections.tsx:468-560 @82a618d4).
    final titleWidget = host.onRenameTask == null
        ? titleText
        : Tooltip(
            message: s.t('rename'),
            child: InkResponse(
              key: const Key('hdr-title'),
              onTap: host.onRenameTask,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 6),
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  Flexible(child: titleText),
                ]),
              ),
            ),
          );
    return SafeArea(
      bottom: false,
      child: SizedBox(
        height: stripHeight,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8),
          child: Row(children: [
            if (host.onFind != null)
              _Round(const Key('hdr-find'), PaneGlyph.search, 'Find',
                  host.onFind!, circle, pitch,
                  gs: gs, gc: gc, flat: flat),
            if (host.onToggleSidebar != null)
              _Round(const Key('hdr-sidebar'), PaneGlyph.sidebar,
                  s.t('sidebar'), host.onToggleSidebar!, circle, pitch,
                  gs: gs, gc: gc, flat: flat),
            if (host.onNewTask != null)
              _Round(const Key('hdr-new'), PaneGlyph.newChat, s.t('newTask'),
                  host.onNewTask!, circle, pitch,
                  gs: gs, gc: gc, flat: flat),
            if (host.onOpenWorkspace != null)
              _Round(const Key('hdr-workspace'), PaneGlyph.folder,
                  s.t('workspace'), host.onOpenWorkspace!, circle, pitch,
                  glass: false, gs: gs, gc: gc, flat: flat),
            Expanded(
              child: Semantics(
                header: true,
                child: grouped
                    ? Center(child: titleWidget)
                    : Padding(
                        padding:
                            const EdgeInsetsDirectional.only(start: 4, end: 12),
                        child: titleWidget,
                      ),
              ),
            ),
            if (busy)
              const Padding(
                padding: EdgeInsetsDirectional.only(end: 8),
                child: SizedBox(
                    width: 16,
                    height: 16,
                    child: CircularProgressIndicator(strokeWidth: 2)),
              ),
            if (host.onToggleTerminal != null)
              _Round(const Key('hdr-terminal'), PaneGlyph.terminal,
                  s.t('terminal'), host.onToggleTerminal!, circle, pitch,
                  gs: gs, gc: gc, flat: flat),
            if (host.onToggleSidePane != null)
              _Round(const Key('hdr-sidepane'), PaneGlyph.panel,
                  s.t('sidePane'), host.onToggleSidePane!, circle, pitch,
                  gs: gs, gc: gc, flat: flat),
            if (host.onTaskActions != null)
              _Round(const Key('hdr-more'), PaneGlyph.more, s.t('more'),
                  host.onTaskActions!, circle, pitch,
                  gs: gs, gc: gc, flat: flat),
          ]),
        ),
      ),
    );
  }
}

class _Round extends StatelessWidget {
  const _Round(
      Key key, this.icon, this.tooltip, this.onTap, this.circle, this.pitch,
      {this.glass = true, this.gs, this.gc, this.flat})
      : super(key: key);
  final PaneGlyph icon;
  final String tooltip;
  final VoidCallback onTap;
  final double circle;
  final double pitch;
  final bool glass;
  final double? gs;
  final Color? gc;
  final Color? flat;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final glyph = icon == PaneGlyph.folder
        ? CustomPaint(
            size: const Size(17, 17),
            painter: PaneGlyphPainter(icon, c.foregroundSubtle))
        : CustomPaint(
            size: Size(gs ?? 20, gs ?? 20),
            painter: PaneGlyphPainter(icon, gc ?? c.foreground));
    return Tooltip(
      message: tooltip,
      child: InkResponse(
        onTap: onTap,
        radius: pitch / 2,
        child: SizedBox(
          width: pitch,
          height: pitch,
          child: Center(
            child: glass
                ? Container(
                    width: circle,
                    height: circle,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: flat ?? const Color(0x9E161616),
                      border: flat != null
                          ? null
                          : Border.all(color: const Color(0x0DFFFFFF)),
                    ),
                    child: glyph,
                  )
                : glyph,
          ),
        ),
      ),
    );
  }
}

enum PaneGlyph {
  sidebar,
  newChat,
  folder,
  terminal,
  panel,
  plus,
  hand,
  search,
  more
}

/// Thin (1.5px) outline glyphs on a 24 grid, same shapes as the original.
class PaneGlyphPainter extends CustomPainter {
  PaneGlyphPainter(this.g, this.color);
  final PaneGlyph g;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = (g == PaneGlyph.plus || g == PaneGlyph.hand) ? 0.9 : 1.5
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final path = Path();
    switch (g) {
      case PaneGlyph.sidebar:
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 18, 18), const Radius.circular(2)));
        path.moveTo(9, 3);
        path.lineTo(9, 21);
        path.moveTo(14, 9.5);
        path.lineTo(16.5, 12);
        path.lineTo(14, 14.5);
      case PaneGlyph.newChat:
        path.moveTo(7.9, 20);
        path.arcToPoint(const Offset(4, 16.1),
            radius: const Radius.circular(9), largeArc: true, clockwise: false);
        path.lineTo(2, 22);
        path.close();
        path.moveTo(8, 12);
        path.lineTo(16, 12);
        path.moveTo(12, 8);
        path.lineTo(12, 16);
      case PaneGlyph.folder:
        path.moveTo(4, 20);
        path.lineTo(20, 20);
        path.arcToPoint(const Offset(22, 18),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(22, 8);
        path.arcToPoint(const Offset(20, 6),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(12.5, 6);
        path.lineTo(10.7, 3.7);
        path.arcToPoint(const Offset(9, 3),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(4, 3);
        path.arcToPoint(const Offset(2, 5),
            radius: const Radius.circular(2), clockwise: false);
        path.lineTo(2, 18);
        path.arcToPoint(const Offset(4, 20),
            radius: const Radius.circular(2), clockwise: false);
      case PaneGlyph.terminal:
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 18, 18), const Radius.circular(2)));
        path.moveTo(7, 11);
        path.lineTo(9, 9);
        path.lineTo(7, 7);
        path.moveTo(11, 13);
        path.lineTo(15, 13);
      case PaneGlyph.panel:
        path.addRRect(RRect.fromRectAndRadius(
            const Rect.fromLTWH(3, 3, 18, 18), const Radius.circular(2)));
        path.moveTo(9, 3);
        path.lineTo(9, 21);
        path.moveTo(16, 9.5);
        path.lineTo(13.5, 12);
        path.lineTo(16, 14.5);
      case PaneGlyph.plus:
        path.moveTo(5, 12);
        path.lineTo(19, 12);
        path.moveTo(12, 5);
        path.lineTo(12, 19);
      case PaneGlyph.more:
        // Three dots, filled: stroked circles at this size read as rings.
        final dot = Paint()
          ..color = color
          ..style = PaintingStyle.fill;
        for (final x in const [5.0, 12.0, 19.0]) {
          canvas.drawCircle(Offset(x, 12), 1.7, dot);
        }
      case PaneGlyph.search:
        path.addOval(
            Rect.fromCircle(center: const Offset(10.5, 10.5), radius: 6.5));
        path.moveTo(15.5, 15.5);
        path.lineTo(20, 20);
        break;
      case PaneGlyph.hand:
        const r = Radius.circular(2);
        path.moveTo(18, 11);
        path.lineTo(18, 6);
        path.arcToPoint(const Offset(14, 6), radius: r, clockwise: false);
        path.lineTo(14, 11);
        path.moveTo(14, 10);
        path.lineTo(14, 4);
        path.arcToPoint(const Offset(10, 4), radius: r, clockwise: false);
        path.lineTo(10, 6);
        path.moveTo(10, 10.5);
        path.lineTo(10, 6);
        path.arcToPoint(const Offset(6, 6), radius: r, clockwise: false);
        path.lineTo(6, 14);
        path.moveTo(18, 8);
        path.arcToPoint(const Offset(22, 8), radius: r, largeArc: true);
        path.lineTo(22, 14);
        path.arcToPoint(const Offset(14, 22), radius: const Radius.circular(8));
        path.lineTo(12, 22);
        path.cubicTo(9.2, 22, 7.5, 21.14, 6.01, 19.66);
        path.lineTo(2.41, 16.06);
        path.arcToPoint(const Offset(5.24, 13.24), radius: r);
        path.lineTo(7, 15);
    }
    canvas.drawPath(path, p);
  }

  @override
  bool shouldRepaint(PaneGlyphPainter o) => o.g != g || o.color != color;
}

/// Thin outline glyph used by the header and composer.
class PaneGlyphIcon extends StatelessWidget {
  const PaneGlyphIcon(this.glyph, {super.key, this.size = 20, this.color});
  final PaneGlyph glyph;
  final double size;
  final Color? color;
  @override
  Widget build(BuildContext context) => CustomPaint(
      size: Size(size, size),
      painter: PaneGlyphPainter(glyph, color ?? context.colors.foreground));
}
