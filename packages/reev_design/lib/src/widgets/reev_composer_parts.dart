import 'package:material_ui/material_ui.dart';

import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_feedback.dart';
import '../tokens/reev_legible.dart';

class ReevOption<T> {
  const ReevOption({
    required this.value,
    required this.label,
    this.subtitle,
    this.icon,
    this.dividerBefore = false,
  });
  final T value;
  final String label;
  final String? subtitle;
  final IconData? icon;

  /// Draws a divider above this row (group boundary). Ignored on the first row.
  final bool dividerBefore;
}

/// One labelled block of options in a [ReevSelectMenu]-style popup: an optional
/// header line (a provider name) over its rows. Grouping lives here rather than
/// in each menu so every picker renders groups the same way.
class ReevOptionSection<T> {
  const ReevOptionSection({this.label, required this.options});
  final String? label;
  final List<ReevOption<T>> options;
}

/// Model / provider / effort menu button: current label + chevron, 48dp, opens
/// a popup list with a check on the selected row (not color-only). Used for
/// ComposerModelMenu, ComposerProviderMenu and the effort selector.
class ReevSelectMenu<T> extends StatelessWidget {
  const ReevSelectMenu({
    super.key,
    required this.options,
    required this.selected,
    required this.onSelected,
    required this.semanticLabel,
    this.icon,
    this.restoreFocusTo,
  });

  final List<ReevOption<T>> options;
  final T selected;
  final ValueChanged<T> onSelected;

  /// Localized name of what this menu chooses ("Model", "Provider").
  final String semanticLabel;
  final IconData? icon;

  /// Checklist C4: after the menu closes (pick or dismiss) focus returns here,
  /// normally the composer input's FocusNode. Null keeps the platform default.
  final FocusNode? restoreFocusTo;

  static const double _menuMinW = 256;
  static const double _menuMaxW = 320;
  // PopupMenu vertical padding (8 top + 8 bottom) and PopupMenuItem
  // horizontal padding (16 each side), icon slot 24, check 18 + gap 8.
  static const double _menuPadV = 16;
  static const double _itemPadH = 32;

  /// Real popup height: each row is measured with the theme text styles at the
  /// current text scale, wrapped at the menu width the popup will get.
  double _menuHeight(BuildContext context) {
    final typography = context.typography;
    final scaler = MediaQuery.textScalerOf(context);
    final dir = Directionality.of(context);
    TextPainter tp(String t, TextStyle st, double w) => TextPainter(
      text: TextSpan(text: t, style: st),
      textDirection: dir,
      textScaler: scaler,
    )..layout(maxWidth: w);
    double chrome(ReevOption<T> o) =>
        _itemPadH + 24 + (o.value == selected ? 8 + 18 : 0);
    // Menu width = widest unwrapped row, clamped to the constraints.
    var want = _menuMinW;
    for (final o in options) {
      var w = tp(o.label, typography.base, double.infinity).width;
      if (o.subtitle != null) {
        final sw = tp(o.subtitle!, typography.sm, double.infinity).width;
        if (sw > w) w = sw;
      }
      final t = w + chrome(o);
      if (t > want) want = t;
    }
    final menuW = want.clamp(_menuMinW, _menuMaxW).toDouble();
    var h = _menuPadV;
    for (var i = 0; i < options.length; i++) {
      final o = options[i];
      final w = menuW - chrome(o);
      var rowH = tp(o.label, typography.base, w).height;
      if (o.subtitle != null) rowH += tp(o.subtitle!, typography.sm, w).height;
      h += rowH < ReevSpacing.minTouchTarget
          ? ReevSpacing.minTouchTarget
          : rowH;
      if (i > 0 && o.dividerBefore) h += 1;
    }
    return h;
  }

  PopupMenuEntry<T> _item(BuildContext context, ReevOption<T> o) {
    final colors = context.colors;
    final typography = context.typography;
    return PopupMenuItem<T>(
      value: o.value,
      height: ReevSpacing.minTouchTarget,
      child: Row(
        children: [
          SizedBox(
            width: 24,
            child: o.icon != null
                ? Icon(o.icon, size: 18, color: colors.foregroundSubtle)
                : null,
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  o.label,
                  style: typography.base.copyWith(
                    color: colors.foreground,
                    fontWeight: o.value == selected
                        ? FontWeight.w500
                        : FontWeight.w400,
                  ),
                ),
                if (o.subtitle != null)
                  Text(
                    o.subtitle!,
                    style: typography.sm.copyWith(
                      color: reevLegibleText(
                        colors.foregroundSubtle,
                        colors.background,
                        colors.foreground,
                      ),
                    ),
                  ),
              ],
            ),
          ),
          // Trailing check on the selected row (original mode menu);
          // selection is never conveyed by color or weight alone.
          if (o.value == selected) ...[
            const SizedBox(width: ReevSpacing.s2),
            Icon(Icons.check, size: 18, color: colors.brand),
          ],
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final current = options.firstWhere(
      (o) => o.value == selected,
      orElse: () => options.first,
    );
    return PopupMenuButton<T>(
      tooltip: semanticLabel,
      onSelected: (v) {
        onSelected(v);
        restoreFocusTo?.requestFocus();
      },
      onCanceled: () => restoreFocusTo?.requestFocus(),
      color: colors.menu,
      elevation: 0,
      shadowColor: const Color(0x66000000),
      shape: RoundedRectangleBorder(
        borderRadius: context.shape.xlRadius,
        side: BorderSide(color: context.glass.surfaceBorder),
      ),
      constraints: const BoxConstraints(
        minWidth: _menuMinW,
        maxWidth: _menuMaxW,
      ),
      // Composer controls sit at the bottom: open the menu upward (as the
      // original does). The offset is the measured menu height (real text
      // metrics at the current text scale), so it hugs the button at any
      // font size; Flutter clamps it on screen when there is no room.
      offset: Offset(0, -_menuHeight(context)),
      itemBuilder: (_) => [
        for (var i = 0; i < options.length; i++) ...[
          if (i > 0 && options[i].dividerBefore)
            const PopupMenuDivider(height: 1),
          _item(context, options[i]),
        ],
      ],
      child: Semantics(
        button: true,
        label: '$semanticLabel: ${current.label}',
        excludeSemantics: true,
        child: ConstrainedBox(
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
            minWidth: ReevSpacing.minTouchTarget,
          ),
          child: Padding(
            padding: const EdgeInsetsDirectional.symmetric(
              horizontal: ReevSpacing.s2,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (icon != null) ...[
                  Icon(icon, size: 16, color: colors.foregroundSubtle),
                  const SizedBox(width: ReevSpacing.s1),
                ],
                Flexible(
                  child: Text(
                    current.label,
                    overflow: TextOverflow.ellipsis,
                    style: typography.base.copyWith(
                      color: reevLegibleText(
                        colors.foregroundSubtle,
                        colors.background,
                        colors.foreground,
                      ),
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ),
                Icon(
                  Icons.expand_more,
                  size: 18,
                  color: colors.foregroundSubtle,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Thought (reasoning effort) slider: discrete steps with a text value, so
/// the level is never conveyed by thumb position alone. 48dp tall; RTL flips
/// the track direction (Slider follows Directionality).
class ReevThoughtSlider extends StatelessWidget {
  const ReevThoughtSlider({
    super.key,
    required this.levels,
    required this.index,
    required this.onChanged,
    required this.semanticLabel,
  });

  /// Localized level names, low to high ("Off", "Low", "Medium", "High").
  final List<String> levels;
  final int index;
  final ValueChanged<int> onChanged;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return Semantics(
      label: semanticLabel,
      value: levels[index],
      child: ConstrainedBox(
        constraints: const BoxConstraints(
          minHeight: ReevSpacing.minTouchTarget,
          minWidth: 160,
        ),
        child: Row(
          children: [
            Expanded(
              child: SliderTheme(
                data: SliderThemeData(
                  trackHeight: 4,
                  activeTrackColor: colors.brand,
                  inactiveTrackColor: colors.border,
                  thumbColor: colors.brand,
                  overlayColor: colors.brand.withValues(alpha: 0.16),
                  activeTickMarkColor: colors.primaryForeground,
                  inactiveTickMarkColor: colors.foregroundSubtle,
                ),
                child: ExcludeSemantics(
                  child: Slider(
                    min: 0,
                    max: (levels.length - 1).toDouble(),
                    divisions: levels.length - 1,
                    value: index.toDouble(),
                    onChanged: (v) => onChanged(v.round()),
                  ),
                ),
              ),
            ),
            ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 48),
              child: Text(
                levels[index],
                textAlign: TextAlign.center,
                style: typography.sm.copyWith(
                  color: colors.foreground,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// One pending attachment in the composer.
class ReevAttachment {
  const ReevAttachment({
    required this.id,
    required this.name,
    this.image,
    this.isImage = false,
    this.uploading = false,
    this.failed = false,
    this.committing = false,
    this.statusLabel,
    this.onRetry,
    this.retryLabel,
  });
  final String id;
  final String name;
  final ImageProvider? image;
  final bool isImage;
  final bool uploading;
  final bool failed;

  /// The bytes are up and the host is committing them (reference
  /// `committing`, useComposerAttachments.ts:419-420 @82a618d4): a percentage would sit at
  /// 100 and say nothing, so the chip shows the working dot instead.
  final bool committing;

  /// Localized status line under the name: "Uploading 42%", "Finishing
  /// upload", "Upload failed: ...". Null hides it, which is what a queued or
  /// finished upload wants (reference hides the status for ready items).
  final String? statusLabel;

  /// Per-attachment retry, offered only when [failed]. The reference has the
  /// same control inside the chip (ConversationComposer.tsx:2602-2609 @82a618d4,
  /// `chat.attachments.upload.retry` -> `retryAttachment`), so it
  /// sits before the X, never on top of it. The phone-report reason for that
  /// ordering is ours; no such comment is in the reference at that sha.
  final VoidCallback? onRetry;
  final String? retryLabel;
}

/// Horizontal strip of pending attachments (pasted or picked). Each item has
/// a 48dp remove target; failure is icon + text, not color only.
class ReevAttachmentStrip extends StatelessWidget {
  const ReevAttachmentStrip({
    super.key,
    required this.attachments,
    required this.onRemove,
    this.removeLabel = '',
    this.failedLabel = '',
    this.removeLabelFor,
    this.failedLabelFor,
    this.compact = false,
  });

  /// Fixed 44dp single row (chip 36dp, remove target 44dp): the composer
  /// keeps its size when attachments are added; the strip scrolls sideways.
  final bool compact;
  final List<ReevAttachment> attachments;
  final ValueChanged<ReevAttachment> onRemove;

  /// Localized "Remove" (combined with the file name for semantics).
  final String removeLabel;
  final String failedLabel;

  /// Whole-string localized labels per file name (word order differs per
  /// language, so they cannot be composed). Take precedence over the plain
  /// labels above: removeLabelFor(name) = "Remove {name}", failedLabelFor(name)
  /// = "{name}, failed".
  final String Function(String name)? removeLabelFor;
  final String Function(String name)? failedLabelFor;

  @override
  Widget build(BuildContext context) {
    if (attachments.isEmpty) return const SizedBox.shrink();
    final colors = context.colors;
    final typography = context.typography;
    if (compact) return _compactStrip(context);
    return SizedBox(
      height: 84,
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        // Room for the 48dp remove target that overhangs the card corner.
        padding: const EdgeInsetsDirectional.only(top: 12, end: 12, bottom: 8),
        itemCount: attachments.length,
        separatorBuilder: (_, _) => const SizedBox(width: ReevSpacing.s2),
        itemBuilder: (c, i) {
          final a = attachments[i];
          return Stack(
            clipBehavior: Clip.none,
            children: [
              Semantics(
                label: a.failed
                    ? (failedLabelFor?.call(a.name) ??
                          '${a.name}, $failedLabel')
                    : a.name,
                liveRegion: a.failed,
                container: true,
                child: Container(
                  width: a.isImage ? 64 : 140,
                  height: 64,
                  alignment: AlignmentDirectional.center,
                  padding: const EdgeInsetsDirectional.all(ReevSpacing.s2),
                  decoration: BoxDecoration(
                    color: colors.panel,
                    borderRadius: context.shape.xlRadius,
                    border: Border.all(
                      color: a.failed ? colors.destructive : colors.border,
                    ),
                    image: a.isImage && a.image != null
                        ? DecorationImage(image: a.image!, fit: BoxFit.cover)
                        : null,
                  ),
                  child: a.isImage
                      ? (a.uploading
                            ? const ReevWorkingDot()
                            : a.failed
                            ? Icon(
                                Icons.error_outline,
                                color: colors.destructive,
                              )
                            : null)
                      : Row(
                          children: [
                            Icon(
                              a.failed
                                  ? Icons.error_outline
                                  : Icons.insert_drive_file_outlined,
                              size: 18,
                              color: a.failed
                                  ? colors.destructive
                                  : colors.foregroundSubtle,
                            ),
                            const SizedBox(width: ReevSpacing.s1),
                            Expanded(
                              child: Text(
                                a.name,
                                maxLines: 2,
                                overflow: TextOverflow.ellipsis,
                                style: typography.sm.copyWith(
                                  color: colors.foreground,
                                ),
                              ),
                            ),
                          ],
                        ),
                ),
              ),
              PositionedDirectional(
                top: -12,
                end: -12,
                child: Semantics(
                  button: true,
                  label:
                      removeLabelFor?.call(a.name) ?? '$removeLabel ${a.name}',
                  onTap: () => onRemove(a),
                  excludeSemantics: true,

                  child: InkWell(
                    customBorder: const CircleBorder(),
                    onTap: () => onRemove(a),
                    child: SizedBox(
                      width: ReevSpacing.minTouchTarget,
                      height: ReevSpacing.minTouchTarget,
                      child: Center(
                        child: Container(
                          width: 22,
                          height: 22,
                          decoration: BoxDecoration(
                            color: colors.foreground,
                            shape: BoxShape.circle,
                          ),
                          child: Icon(
                            Icons.close,
                            size: 14,
                            color: colors.background,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}

extension on ReevAttachmentStrip {
  Widget _compactStrip(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return SizedBox(
      height: MediaQuery.textScalerOf(context).scale(44),
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        itemCount: attachments.length,
        separatorBuilder: (_, _) => const SizedBox(width: ReevSpacing.s2),
        itemBuilder: (c, i) {
          final a = attachments[i];
          final border = a.failed ? colors.destructive : colors.border;
          return Semantics(
            label: a.failed
                ? (a.statusLabel ??
                      failedLabelFor?.call(a.name) ??
                      '${a.name}, $failedLabel')
                : (a.statusLabel == null
                      ? a.name
                      : '${a.name}, ${a.statusLabel}'),
            liveRegion: a.failed,
            container: true,
            child: Center(
              child: Container(
                constraints: const BoxConstraints(
                  maxWidth: 168,
                  minHeight: 36,
                ),
                padding: const EdgeInsetsDirectional.only(start: 4),
                decoration: BoxDecoration(
                  color: colors.panel,
                  borderRadius: BorderRadius.circular(10),
                  border: Border.all(color: border),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 28,
                      height: 28,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(7),
                        color: colors.foreground.withValues(alpha: 0.06),
                        image: a.isImage && a.image != null
                            ? DecorationImage(
                                image: a.image!,
                                fit: BoxFit.cover,
                              )
                            : null,
                      ),
                      child: (a.uploading || a.committing)
                          ? const ReevWorkingDot()
                          : (a.isImage && a.image != null && !a.failed)
                          ? null
                          : Icon(
                              a.failed
                                  ? Icons.error_outline
                                  : a.isImage
                                  ? Icons.image_outlined
                                  : Icons.insert_drive_file_outlined,
                              size: 16,
                              color: a.failed
                                  ? colors.destructive
                                  : colors.foregroundSubtle,
                            ),
                    ),
                    const SizedBox(width: ReevSpacing.s2),
                    Flexible(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        mainAxisAlignment: MainAxisAlignment.center,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            a.name,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: typography.sm.copyWith(
                              color: colors.foreground,
                            ),
                          ),
                          if (a.statusLabel != null)
                            Text(
                              a.statusLabel!,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: typography.xs.copyWith(
                                color: a.failed
                                    ? colors.destructive
                                    : colors.foregroundSubtle,
                              ),
                            ),
                        ],
                      ),
                    ),
                    if (a.failed && a.onRetry != null)
                      Semantics(
                        button: true,
                        label: a.retryLabel ?? '',
                        excludeSemantics: true,
                        child: InkWell(
                          customBorder: const CircleBorder(),
                          onTap: a.onRetry,
                          child: SizedBox(
                            width: 32,
                            height: ReevSpacing.minTouchTarget,
                            child: Icon(
                              Icons.refresh_rounded,
                              size: 16,
                              color: colors.destructive,
                            ),
                          ),
                        ),
                      ),
                    Semantics(
                      button: true,
                      label:
                          removeLabelFor?.call(a.name) ??
                          '$removeLabel ${a.name}',
                      child: InkWell(
                        customBorder: const CircleBorder(),
                        onTap: () => onRemove(a),
                        // 44dp target centred on a 16dp glyph; the chip is 36dp
                        // so the target overhangs vertically (hit-test only).
                        child: SizedBox(
                          width: 36,
                          height: ReevSpacing.minTouchTarget,
                          child: Icon(
                            Icons.close,
                            size: 16,
                            color: colors.foregroundSubtle,
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}

/// Bottom dock: swaps between composer, permission dock, share confirmation
/// etc. with slide-up + fade (ConversationBottomDockTransition). The size
/// animates so the timeline above reflows smoothly. Reduced motion: instant.
class ReevBottomDock extends StatelessWidget {
  const ReevBottomDock({super.key, required this.dockId, required this.child});

  /// Identity of the current dock; changing it triggers the transition.
  final Object dockId;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final motion = context.motion;
    final d = motion.effective(motion.base);
    final switcher = AnimatedSwitcher(
      duration: d,
      switchInCurve: motion.curve,
      switchOutCurve: ReevMotion.curveIn,
      layoutBuilder: (current, previous) => Stack(
        alignment: Alignment.bottomCenter,
        children: [...previous, ?current],
      ),
      transitionBuilder: (child, anim) => FadeTransition(
        opacity: anim,
        child: SlideTransition(
          position: Tween<Offset>(
            begin: const Offset(0, 0.15),
            end: Offset.zero,
          ).animate(anim),
          child: child,
        ),
      ),
      child: KeyedSubtree(key: ValueKey<Object>(dockId), child: child),
    );
    if (d == Duration.zero) return switcher;
    return AnimatedSize(
      duration: d,
      curve: motion.curve,
      alignment: Alignment.bottomCenter,
      child: switcher,
    );
  }
}

/// One passage quoted into the draft, as the strip draws it.
///
/// The label is the passage itself, already trimmed by whoever made the
/// selection; the strip only shortens it for display.
@immutable
class ReevQuote {
  const ReevQuote({required this.id, required this.label});

  final String id;
  final String label;
}

/// Quoted passages above the composer, beside the attachment strip and for the
/// same reason: the composer card keeps its natural size (user ruling on
/// attachments). One horizontal row, fixed height, so adding a quote never
/// moves the field.
class ReevQuoteStrip extends StatelessWidget {
  const ReevQuoteStrip({
    super.key,
    required this.quotes,
    required this.onRemove,
    this.removeLabel = '',
    this.removeLabelFor,
  });

  final List<ReevQuote> quotes;
  final ValueChanged<ReevQuote> onRemove;

  /// Localized "Remove", combined with the passage for the semantics label.
  final String removeLabel;
  final String Function(String passage)? removeLabelFor;

  @override
  Widget build(BuildContext context) {
    if (quotes.isEmpty) return const SizedBox.shrink();
    final colors = context.colors;
    final typography = context.typography;
    return SizedBox(
      height: 44,
      child: ListView.separated(
        scrollDirection: Axis.horizontal,
        padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s1),
        itemCount: quotes.length,
        separatorBuilder: (_, _) => const SizedBox(width: ReevSpacing.s2),
        itemBuilder: (c, i) {
          final q = quotes[i];
          return Semantics(
            container: true,
            label: q.label,
            child: Container(
              constraints: const BoxConstraints(maxWidth: 220),
              padding: const EdgeInsetsDirectional.only(
                start: ReevSpacing.s2,
                end: ReevSpacing.s1,
              ),
              decoration: BoxDecoration(
                color: colors.panel,
                borderRadius: context.shape.xlRadius,
                border: Border.all(color: colors.border),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(
                    Icons.format_quote,
                    size: 16,
                    color: colors.foregroundSubtle,
                  ),
                  const SizedBox(width: ReevSpacing.s1),
                  Flexible(
                    child: Text(
                      q.label,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: typography.sm.copyWith(color: colors.foreground),
                    ),
                  ),
                  IconButton(
                    key: ValueKey('quote-remove-${q.id}'),
                    tooltip: removeLabelFor?.call(q.label) ?? removeLabel,
                    onPressed: () => onRemove(q),
                    icon: Icon(
                      Icons.close,
                      size: 16,
                      color: colors.foregroundSubtle,
                    ),
                  ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }
}
