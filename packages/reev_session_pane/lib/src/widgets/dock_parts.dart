import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'bidi.dart';
import 'pane_glass.dart';

/// Shared shell for the permission and question docks: round tinted badge,
/// title + subtitle, optional trailing widget, body, footer. Bounded to 62% of
/// the screen height; the body scrolls when it does not fit.
class DockShell extends StatelessWidget {
  const DockShell({
    super.key,
    required this.icon,
    required this.title,
    this.subtitle,
    this.trailing,
    required this.body,
    required this.footer,
    this.cardKey,
  });
  final IconData icon;
  final String title;
  final String? subtitle;
  final Widget? trailing;
  final Widget body;
  final Widget footer;
  final Key? cardKey;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final maxH = MediaQuery.sizeOf(context).height * 0.62;
    return Padding(
      padding: EdgeInsets.fromLTRB(
          10, 4, 10, MediaQuery.paddingOf(context).bottom + 12),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxHeight: maxH),
        child: PaneCard(
          key: cardKey,
          shadow: false,
          radius: 24,
          padding: const EdgeInsetsDirectional.fromSTEB(12, 14, 12, 12),
          child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsetsDirectional.only(
                      start: 2, end: 2, bottom: 12),
                  child: Row(children: [
                    Container(
                      width: 34,
                      height: 34,
                      decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: c.interactionAskSurface),
                      child: Icon(icon,
                          size: 18, color: c.interactionAskForeground),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Semantics(
                        header: true,
                        liveRegion: true,
                        child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Text(title,
                                  style: type.base.copyWith(
                                      fontWeight: FontWeight.w600,
                                      color: c.foreground,
                                      height: 1.25)),
                              if (subtitle != null)
                                Text(subtitle!,
                                    style: type.sm.copyWith(
                                        color: c.foregroundSubtle,
                                        height: 1.25)),
                            ]),
                      ),
                    ),
                    if (trailing != null) trailing!,
                  ]),
                ),
                Flexible(child: SingleChildScrollView(child: body)),
                Padding(padding: const EdgeInsets.only(top: 12), child: footer),
              ]),
        ),
      ),
    );
  }
}

/// Selectable option card: radio or checkbox mark, label, wrapping description.
class ChoiceTile extends StatelessWidget {
  const ChoiceTile({
    super.key,
    required this.label,
    this.description,
    required this.selected,
    required this.onTap,
    this.multi = false,
    this.destructive = false,
    this.muted = false,
    this.leading,
  });
  final String label;
  final String? description;
  final bool selected;
  final VoidCallback onTap;
  final bool multi;
  final bool destructive;
  final bool muted;
  final Widget? leading;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final accent = destructive ? c.destructive : c.interactionAskForeground;
    final fill = selected
        ? (destructive
            ? c.destructive.withValues(alpha: 0.10)
            : c.interactionAskSurface.withValues(alpha: 0.55))
        : c.foreground.withValues(alpha: 0.05);
    return Semantics(
      button: true,
      selected: selected,
      inMutuallyExclusiveGroup: !multi,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 120),
            constraints: const BoxConstraints(minHeight: 48),
            padding: const EdgeInsetsDirectional.fromSTEB(12, 10, 12, 10),
            decoration: BoxDecoration(
              color: fill,
              borderRadius: BorderRadius.circular(16),
              border: Border.all(
                  color: selected
                      ? accent.withValues(alpha: 0.75)
                      : c.border.withValues(alpha: 0.45),
                  width: selected ? 1.4 : 1),
            ),
            child: Row(children: [
              _Mark(
                  selected: selected,
                  multi: multi,
                  color: accent,
                  idle: c.foregroundSubtlest),
              const SizedBox(width: 12),
              if (leading != null) ...[leading!, const SizedBox(width: 8)],
              Expanded(
                child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      AutoDirText(label,
                          style: type.base.copyWith(
                              fontWeight: FontWeight.w500,
                              height: 1.3,
                              color: muted && !selected
                                  ? c.foregroundSubtle
                                  : (selected && destructive
                                      ? c.destructive
                                      : c.foreground))),
                      if (description != null)
                        Padding(
                          padding: const EdgeInsets.only(top: 2),
                          child: AutoDirText(description!,
                              style: type.sm.copyWith(
                                  color: c.foregroundSubtle, height: 1.35)),
                        ),
                    ]),
              ),
            ]),
          ),
        ),
      ),
    );
  }
}

class _Mark extends StatelessWidget {
  const _Mark(
      {required this.selected,
      required this.multi,
      required this.color,
      required this.idle});
  final bool selected, multi;
  final Color color, idle;
  @override
  Widget build(BuildContext context) {
    final r = multi ? BorderRadius.circular(6) : BorderRadius.circular(11);
    return AnimatedContainer(
      duration: const Duration(milliseconds: 120),
      width: 22,
      height: 22,
      decoration: BoxDecoration(
        borderRadius: r,
        color: selected ? color : null,
        border: Border.all(color: selected ? color : idle, width: 1.5),
      ),
      child: selected
          ? Icon(multi ? Icons.check : Icons.circle,
              size: multi ? 15 : 8, color: context.colors.background)
          : null,
    );
  }
}

/// +N / -N diff chips and path, parsed from a permission detail string.
class DetailLine extends StatelessWidget {
  const DetailLine(this.detail, {super.key});
  final String detail;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final parts = detail.trim().split(RegExp(r'\s+'));
    final chips = parts.where((p) => RegExp(r'^[+-]\d+$').hasMatch(p)).toList();
    final path =
        parts.where((p) => !RegExp(r'^[+-]\d+$').hasMatch(p)).join(' ');
    return Wrap(
        spacing: 8,
        runSpacing: 4,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          if (path.isNotEmpty)
            LtrIsland(
                child: Text(path,
                    style: type.monoBase.copyWith(
                        fontSize: 11.5,
                        height: 1.3,
                        color: c.foregroundSubtle))),
          for (final ch in chips)
            LtrIsland(
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 1),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(8),
                  color: (ch.startsWith('+') ? c.diffAdded : c.diffRemoved),
                ),
                child: Text(ch,
                    style: type.monoBase.copyWith(
                        fontSize: 11,
                        height: 1.4,
                        color: ch.startsWith('+')
                            ? c.diffAddedForeground
                            : c.diffRemovedForeground)),
              ),
            ),
        ]);
  }
}

enum DockButtonKind { primary, secondary, ghost, destructive }

/// 44px pill button for the docks. Disabled = 40% opacity. [expand] fills the row.
class DockButton extends StatelessWidget {
  const DockButton(
      {super.key,
      required this.label,
      required this.onPressed,
      this.kind = DockButtonKind.primary,
      this.expand = false});
  final String label;
  final VoidCallback? onPressed;
  final DockButtonKind kind;
  final bool expand;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final type = context.typography;
    final (bg, fg, border) = switch (kind) {
      DockButtonKind.primary => (c.primary, c.primaryForeground, null),
      DockButtonKind.destructive => (
          c.destructive,
          c.destructiveForeground,
          null
        ),
      DockButtonKind.secondary => (c.hover, c.foreground, c.border),
      DockButtonKind.ghost => (
          const Color(0x00000000),
          c.foregroundSubtle,
          null
        ),
    };
    final enabled = onPressed != null;
    return Semantics(
      button: true,
      enabled: enabled,
      label: label,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onPressed,
        child: Opacity(
          opacity: enabled ? 1 : 0.4,
          child: Container(
            height: 44,
            constraints:
                BoxConstraints(minWidth: expand ? double.infinity : 84),
            padding: const EdgeInsets.symmetric(horizontal: 20),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: bg,
              borderRadius: BorderRadius.circular(22),
              border: border == null ? null : Border.all(color: border),
            ),
            child: Text(label,
                style: type.base.copyWith(
                    color: fg, fontWeight: FontWeight.w600, height: 1.2)),
          ),
        ),
      ),
    );
  }
}
