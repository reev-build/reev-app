/// The plugin store's own widgets, ported from the reference (zcode v4.0.0
/// `settings/PluginStoreCard.tsx`, `PluginStoreAvatar.tsx`,
/// `PluginStoreListView.tsx` SegmentPill + CollapsibleCardGroup,
/// `PluginStoreDetailView.tsx` HeroSection).
///
/// They are not [SettingsResourceRow]s on purpose. The reference store card is
/// a borderless row on the page surface - 40dp avatar, a badge row that wraps,
/// one line of description, one trailing action - and the list groups cards
/// under a title with a hairline rule instead of inside a rounded card. Drawing
/// them as grouped rows would give a different screen from the reference even
/// though every field is the same.
library;

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';

/// Card avatar: 40dp in the list, 64dp on the detail page.
///
/// `listing.icon` is third-party data, so it is only fetched when it is https
/// ([PluginStoreListing.iconUrl]) and a failed load falls back to the same
/// neutral glyph in the same tile - the reference keeps the tile's shape fixed
/// so a slow or missing image cannot make the row jump.
class PluginStoreAvatar extends StatelessWidget {
  const PluginStoreAvatar({
    super.key,
    required this.item,
    this.size = 40,
    this.radius = 10,
  });
  final StorePluginItem item;
  final double size;
  final double radius;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final url = item.listing?.iconUrl ?? '';
    final glyph = Icon(
      Icons.extension_outlined,
      size: size * 0.45,
      color: c.foregroundSubtle,
    );
    return Container(
      width: size,
      height: size,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(radius),
      ),
      child: url.isEmpty
          ? Center(child: glyph)
          : Image.network(
              url,
              fit: BoxFit.cover,
              width: size,
              height: size,
              errorBuilder: (_, _, _) => Center(child: glyph),
            ),
    );
  }
}

/// "Coding Plan" badge: the reference expresses "this plugin works better with
/// a paid plan", not "this plugin costs money", and does not gate the install on
/// it. Absent when the listing does not declare it.
class PluginStorePaidPlanBadge extends StatelessWidget {
  const PluginStorePaidPlanBadge({super.key, required this.item});
  final StorePluginItem item;

  @override
  Widget build(BuildContext context) {
    if (item.listing?.requiresPaidPlan != true) return const SizedBox.shrink();
    final l = ReevL10n.of(context);
    final t = context.typography;
    // Reference tokens (styles.css --color-plugin-paid-plan-badge): a warm
    // sand capsule in light, a deep brown one in dark. Not the app accent: this
    // badge is about the plan, not about the plugin being selected.
    final dark = Theme.of(context).brightness == Brightness.dark;
    final bg = dark ? const Color(0xFF5A341B) : const Color(0xFFFFE3C8);
    final fg = dark ? const Color(0xFFFFD8B8) : const Color(0xFF4B280F);
    return Tooltip(
      message: l.settingsPluginsStoreRequiresPaidPlan,
      child: Container(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 6,
          vertical: 2,
        ),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: BorderRadius.circular(999),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.workspace_premium, size: 12, color: fg),
            const SizedBox(width: 3),
            Text(
              l.settingsPluginsStorePaidPlanBadge,
              style: t.xs.copyWith(
                color: fg,
                fontWeight: FontWeight.w500,
                height: 1.2,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// "Update" badge: says which installed plugin has a newer version in the
/// marketplace, next to its name, so the reader does not have to open each one.
class PluginStoreUpdateBadge extends StatelessWidget {
  const PluginStoreUpdateBadge({super.key, required this.item});
  final StorePluginItem item;

  @override
  Widget build(BuildContext context) {
    if (!item.hasUpdate) return const SizedBox.shrink();
    final l = ReevL10n.of(context);
    final t = context.typography;
    final c = context.colors;
    return Container(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 6,
        vertical: 2,
      ),
      decoration: BoxDecoration(
        color: c.successSurface,
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.download, size: 12, color: c.successSurfaceForeground),
          const SizedBox(width: 3),
          Text(
            l.settingsPluginsListUpdateAvailable,
            style: t.xs.copyWith(
              color: c.successSurfaceForeground,
              fontWeight: FontWeight.w500,
              height: 1.2,
            ),
          ),
        ],
      ),
    );
  }
}

/// Capsule action button, the reference's `rounded-full` secondary/default
/// button at phone size. 48dp touch target around a 34dp pill.
class StorePillButton extends StatelessWidget {
  const StorePillButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.primary = false,
    this.icon,
    this.busy = false,
  });
  final String label;
  final VoidCallback? onPressed;
  final bool primary;
  final IconData? icon;
  final bool busy;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final fg = primary ? c.primaryForeground : c.foreground;
    final on = busy ? null : onPressed;
    return Semantics(
      button: true,
      label: label,
      onTap: on,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: on,
        child: ConstrainedBox(
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
          ),
          child: Center(
            widthFactor: 1,
            child: Container(
              height: 34,
              padding: const EdgeInsetsDirectional.symmetric(horizontal: 14),
              decoration: BoxDecoration(
                color: primary ? c.primary : c.surface,
                borderRadius: BorderRadius.circular(999),
                border: primary ? null : Border.all(color: c.border),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (busy)
                    SizedBox(
                      width: 13,
                      height: 13,
                      child: CircularProgressIndicator(
                        strokeWidth: 2,
                        color: fg,
                      ),
                    )
                  else if (icon != null)
                    Icon(icon, size: 14, color: fg),
                  if (busy || icon != null) const SizedBox(width: 6),
                  Text(
                    label,
                    maxLines: 1,
                    style: t.sm.copyWith(
                      color: fg,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Install (or restore) the catalog entry. Shows the phase the host reports
/// while it works, because a marketplace install is a download and a bare
/// spinner for ten seconds reads as a hang.
class StoreInstallButton extends StatelessWidget {
  const StoreInstallButton({
    super.key,
    required this.item,
    required this.busy,
    this.onPressed,
  });
  final StorePluginItem item;
  final bool busy;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    return StorePillButton(
      label: busy
          ? l.settingsPluginsMarketplaceInstalling
          : l.settingsPluginsStoreInstall,
      busy: busy,
      onPressed: onPressed,
    );
  }
}

/// In-place update for an installed entry with a newer marketplace version.
class StoreUpdateButton extends StatelessWidget {
  const StoreUpdateButton({
    super.key,
    required this.item,
    required this.busy,
    this.onPressed,
  });
  final StorePluginItem item;
  final bool busy;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    if (!item.hasUpdate) return const SizedBox.shrink();
    return StorePillButton(
      label: l.settingsPluginsDetailUpdate,
      icon: Icons.download,
      busy: busy,
      onPressed: onPressed,
    );
  }
}

/// The "…" menu of an installed entry: enable/disable and uninstall, the
/// reference's `PluginStoreItemMenu`. The divider above Uninstall appears only
/// when there is another item above it - a menu with one item and a rule
/// through it looks like something failed to load.
class StoreItemMenu extends StatelessWidget {
  const StoreItemMenu({
    super.key,
    required this.item,
    required this.busy,
    required this.onToggle,
    required this.onUninstall,
  });
  final StorePluginItem item;
  final bool busy;
  final ValueChanged<bool>? onToggle;
  final VoidCallback? onUninstall;

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    final canToggle = onToggle != null;
    final enabled = item.enabled;
    PopupMenuItem<String> entry(
      String value,
      IconData icon,
      String label, {
      bool destructive = false,
    }) {
      return PopupMenuItem<String>(
        value: value,
        height: ReevSpacing.minTouchTarget,
        child: Row(
          children: [
            Icon(
              icon,
              size: 18,
              color: destructive ? c.destructive : c.foregroundSubtle,
            ),
            const SizedBox(width: ReevSpacing.s3),
            Flexible(
              child: Text(
                label,
                style: t.base.copyWith(
                  color: destructive
                      ? context.legibleStatus(c.destructive)
                      : c.foreground,
                ),
              ),
            ),
          ],
        ),
      );
    }

    return PopupMenuButton<String>(
      tooltip: l.settingsPluginsStoreMenuLabel,
      enabled: !busy,
      color: c.menu,
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(14),
        side: BorderSide(color: c.border),
      ),
      menuPadding: const EdgeInsets.symmetric(vertical: 4),
      constraints: const BoxConstraints(minWidth: 180),
      onSelected: (v) {
        switch (v) {
          case 'toggle':
            onToggle?.call(!enabled);
          case 'uninstall':
            onUninstall?.call();
        }
      },
      itemBuilder: (_) => [
        if (canToggle)
          entry(
            'toggle',
            Icons.power_settings_new,
            enabled
                ? l.settingsPluginsStoreMenuDisable
                : l.settingsPluginsStoreMenuEnable,
          ),
        if (item.installed && onUninstall != null) ...[
          if (canToggle) const PopupMenuDivider(height: 1),
          entry(
            'uninstall',
            Icons.delete_outline,
            l.settingsPluginsDetailUninstall,
            destructive: true,
          ),
        ],
      ],
      child: SizedBox(
        width: 44,
        height: 44,
        child: Center(
          child: busy
              ? SizedBox(
                  width: 14,
                  height: 14,
                  child: CircularProgressIndicator(
                    strokeWidth: 2,
                    color: c.foregroundSubtle,
                  ),
                )
              : Icon(Icons.more_horiz, size: 20, color: c.foregroundSubtle),
        ),
      ),
    );
  }
}

/// One store entry, the reference's `PluginStoreCard`: avatar, name with the
/// paid-plan and update badges, an optional "source is missing" warning, one
/// line of description, and a trailing action - Install when it is not
/// installed, Update + "…" when it is. The whole row opens the detail page;
/// only the trailing controls act in place.
class StoreCard extends StatelessWidget {
  const StoreCard({
    super.key,
    required this.item,
    required this.onOpen,
    this.busy = false,
    this.onInstall,
    this.onUpdate,
    this.onToggle,
    this.onUninstall,
  });
  final StorePluginItem item;
  final VoidCallback onOpen;
  final bool busy;
  final VoidCallback? onInstall;
  final VoidCallback? onUpdate;
  final ValueChanged<bool>? onToggle;
  final VoidCallback? onUninstall;

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    final locale = Localizations.localeOf(context).toLanguageTag();
    final description = resolveLocalizedText(
      locale,
      item.description ?? '',
      item.listing?.descriptionI18n ?? const {},
    );
    return InkWell(
      onTap: onOpen,
      borderRadius: BorderRadius.circular(12),
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: 8,
          vertical: 10,
        ),
        child: Row(
          children: [
            PluginStoreAvatar(item: item),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Wrap(
                    spacing: 6,
                    runSpacing: 3,
                    crossAxisAlignment: WrapCrossAlignment.center,
                    children: [
                      Text(
                        resolveLocalizedText(
                          locale,
                          item.displayName,
                          item.listing?.displayNameI18n ?? const {},
                        ),
                        textDirection: settingsTextDirection(
                          item.displayName,
                          context,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.base.copyWith(
                          color: c.foreground,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      PluginStorePaidPlanBadge(item: item),
                      PluginStoreUpdateBadge(item: item),
                    ],
                  ),
                  if (item.orphaned)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(top: 2),
                      child: Row(
                        children: [
                          Icon(
                            Icons.warning_amber_rounded,
                            size: 13,
                            color: c.warning,
                          ),
                          const SizedBox(width: 4),
                          Expanded(
                            child: Text(
                              l.settingsPluginsStoreSourceMissing,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: t.xs.copyWith(color: c.warning),
                            ),
                          ),
                        ],
                      ),
                    ),
                  if (description.isNotEmpty)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(top: 2),
                      child: Text(
                        description,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        textDirection: settingsTextDirection(
                          description,
                          context,
                        ),
                        style: t.sm.copyWith(color: c.foregroundSubtle),
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(width: 8),
            if (item.installed) ...[
              StoreUpdateButton(item: item, busy: busy, onPressed: onUpdate),
              if (item.hasUpdate) const SizedBox(width: 4),
              StoreItemMenu(
                item: item,
                busy: busy,
                onToggle: onToggle,
                onUninstall: onUninstall,
              ),
            ] else
              StoreInstallButton(item: item, busy: busy, onPressed: onInstall),
          ],
        ),
      ),
    );
  }
}

/// Section title with the reference's hairline rule under it
/// (`StoreSection` in PluginStoreListView).
class StoreSectionHeader extends StatelessWidget {
  const StoreSectionHeader({super.key, required this.title});
  final String title;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(bottom: 8),
          child: Text(
            title,
            style: t.lg.copyWith(
              color: c.foreground,
              fontWeight: FontWeight.w600,
            ),
          ),
        ),
        Container(height: 1, color: c.surface),
      ],
    );
  }
}

/// Segment pill: Public / Community / Personal. Selected reads as a filled
/// pill, the other two as plain labels, the reference's `SegmentPill`.
class StoreSegmentPill extends StatelessWidget {
  const StoreSegmentPill({
    super.key,
    required this.label,
    required this.active,
    required this.onTap,
  });
  final String label;
  final bool active;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      button: true,
      selected: active,
      label: label,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 40),
          child: Center(
            widthFactor: 1,
            child: Container(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: 12,
                vertical: 6,
              ),
              decoration: BoxDecoration(
                color: active ? c.selected : Colors.transparent,
                borderRadius: BorderRadius.circular(999),
              ),
              child: Text(
                label,
                style: t.base.copyWith(
                  color: active ? c.foreground : c.foregroundSubtle,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Test hook, in the spirit of Flutter's own `debugNetworkImageHttpClientProvider`:
/// while it is set, the hero band loads the listing's banner through it instead
/// of the network, so a golden can show a real image with no HTTP client. Null
/// in production, where the band uses [NetworkImage].
@visibleForTesting
ImageProvider Function(String url)? debugStoreHeroImageProvider;

/// The reference's hero band (`PluginStoreDetailView.tsx` HeroSection): the
/// page's own theme gradient, the listing's banner over it at 80% opacity, a
/// black 15% wash so the capsules read over any artwork, and the example
/// prompts stacked as dark translucent capsules. The band draws when there is a
/// banner or a prompt to show, and not otherwise.
///
/// A prompt capsule starts a new task with that prompt, so capsules only appear
/// when the page can start one; the banner and its enlarge button do not depend
/// on that.
class StoreHeroSection extends StatefulWidget {
  const StoreHeroSection({
    super.key,
    required this.item,
    required this.prompts,
    required this.onUsePrompt,
    this.heroImageUrl,
  });
  final StorePluginItem item;
  final List<String> prompts;
  final void Function(String prompt) onUsePrompt;

  /// The listing's own banner ([PluginStoreListing.heroImageUrl], https only).
  /// Null when the listing has none, which is not an error.
  final String? heroImageUrl;

  @override
  State<StoreHeroSection> createState() => _StoreHeroSectionState();
}

class _StoreHeroSectionState extends State<StoreHeroSection> {
  /// Reference `heroFailed`: a banner that fails to load is gone, and with it
  /// the enlarge button - the reference hides both together rather than showing
  /// a button that would open a broken image.
  bool _heroFailed = false;

  /// Reference `resolveExamplePromptDocumentIcon`: a prompt that names a pdf
  /// gets the pdf glyph, a spreadsheet extension gets the sheet, everything
  /// else the document glyph.
  static IconData _iconFor(String prompt) {
    final p = prompt.toLowerCase();
    if (RegExp(r'\bpdf\b').hasMatch(p)) return Icons.picture_as_pdf_outlined;
    if (RegExp(r'\b(csv|xlsx|excel)\b').hasMatch(p)) {
      return Icons.table_chart_outlined;
    }
    return Icons.description_outlined;
  }

  void _failed() {
    if (!mounted) return;
    setState(() => _heroFailed = true);
  }

  @override
  Widget build(BuildContext context) {
    final t = context.typography;
    final dark = Theme.of(context).brightness == Brightness.dark;
    final locale = Localizations.localeOf(context).toLanguageTag();
    final name = resolveLocalizedText(
      locale,
      widget.item.displayName,
      widget.item.listing?.displayNameI18n ?? const {},
    );
    // Reference getThemeHeroPalette, zai-dark / zai-light rows: the band is the
    // page's own theme, not the plugin's, so it cannot be mistaken for the
    // plugin's own artwork.
    final base = dark ? const Color(0xFF161616) : const Color(0xFFFFFFFF);
    final mid = dark ? const Color(0xFF202020) : const Color(0xFFF8F8F8);
    final end = dark ? const Color(0xFF001D3D) : const Color(0xFFEBF4FF);
    final url = widget.heroImageUrl;
    final hero = url == null || _heroFailed
        ? null
        : (debugStoreHeroImageProvider ?? NetworkImage.new)(url);
    return ClipRRect(
      // Reference `rounded-xl`: 12, not the 16 a card uses.
      borderRadius: BorderRadius.circular(12),
      child: Container(
        // Reference `min-h-72` on a phone; on a wide layout it becomes a 3:1
        // banner, which this page does not reach at phone widths.
        height: 288,
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [base, mid, end],
            stops: const [0, 0.42, 1],
          ),
        ),
        child: Stack(
          children: [
            Positioned(
              left: -40,
              top: -50,
              child: _Glow(
                color: dark ? const Color(0x2E4099FF) : const Color(0x330B7FFF),
                size: 220,
              ),
            ),
            Positioned(
              right: -30,
              bottom: -60,
              child: _Glow(
                color: dark ? const Color(0x2980BEFF) : const Color(0x3380BEFF),
                size: 200,
              ),
            ),
            if (hero != null)
              Positioned.fill(
                child: Opacity(
                  opacity: 0.8,
                  child: Image(
                    key: const ValueKey('store-hero-image'),
                    image: hero,
                    fit: BoxFit.cover,
                    // A broken banner hides itself and the enlarge button, and
                    // leaves the gradient behind.
                    errorBuilder: (_, _, _) {
                      WidgetsBinding.instance.addPostFrameCallback(
                        (_) => _failed(),
                      );
                      return const SizedBox.shrink();
                    },
                  ),
                ),
              ),
            // Reference `bg-black/15` wash between the artwork and the text.
            const Positioned.fill(child: ColoredBox(color: Color(0x26000000))),
            if (widget.prompts.isNotEmpty)
              Positioned.fill(
                child: Padding(
                  // Reference `p-5`.
                  padding: const EdgeInsets.all(20),
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.center,
                    spacing: 16,
                    children: [
                      for (final p in widget.prompts)
                        _PromptPill(
                          key: ValueKey('store-prompt-$p'),
                          icon: _iconFor(p),
                          name: name,
                          prompt: p,
                          onTap: () => widget.onUsePrompt(p),
                          style: t,
                        ),
                    ],
                  ),
                ),
              ),
            if (hero != null)
              Positioned(
                // Reference `right-3 top-3`, physical, not directional.
                right: 12,
                top: 12,
                // Reference `variant="secondary"` on a 36dp icon button: an
                // opaque chip in the page's own surface colour, so it keeps
                // its contrast over whatever artwork the listing ships.
                child: Material(
                  color: dark
                      ? const Color(0xFF2A2A2A)
                      : const Color(0xFFFFFFFF),
                  shape: const CircleBorder(),
                  clipBehavior: Clip.antiAlias,
                  child: InkWell(
                    key: const ValueKey('store-hero-preview'),
                    onTap: () => _preview(context, hero, name),
                    customBorder: const CircleBorder(),
                    child: SizedBox(
                      width: 36,
                      height: 36,
                      child: Icon(
                        Icons.open_in_full,
                        size: 16,
                        color: dark
                            ? const Color(0xFFEDEDED)
                            : const Color(0xFF1A1A1A),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }

  /// Reference DialogContent: the banner alone at up to 80% of the viewport
  /// height, contained rather than cropped, titled with the plugin's name.
  void _preview(BuildContext context, ImageProvider hero, String name) {
    showDialog<void>(
      context: context,
      builder: (ctx) => Dialog(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                name,
                style: Theme.of(
                  ctx,
                ).textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 12),
              Flexible(
                child: Image(image: hero, fit: BoxFit.contain),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Glow extends StatelessWidget {
  const _Glow({required this.color, required this.size});
  final Color color;
  final double size;
  @override
  Widget build(BuildContext context) => Container(
    width: size,
    height: size,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      gradient: RadialGradient(colors: [color, color.withValues(alpha: 0)]),
    ),
  );
}

class _PromptPill extends StatelessWidget {
  const _PromptPill({
    super.key,
    required this.icon,
    required this.name,
    required this.prompt,
    required this.onTap,
    required this.style,
  });
  final IconData icon;
  final String name;
  final String prompt;
  final VoidCallback onTap;
  final ReevTypography style;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: true,
      label: '$name: $prompt',
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: Container(
          constraints: const BoxConstraints(maxWidth: 560),
          padding: const EdgeInsetsDirectional.fromSTEB(12, 10, 8, 10),
          decoration: BoxDecoration(
            color: const Color(0xC0000000),
            borderRadius: BorderRadius.circular(999),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon, size: 22, color: const Color(0xFFFFFFFF)),
              const SizedBox(width: 10),
              // Name and prompt on one flowing line, the reference's shape:
              // the name reads as a label on the sentence rather than a second
              // heading above it.
              Flexible(
                child: Text.rich(
                  TextSpan(
                    children: [
                      TextSpan(
                        text: '$name  ',
                        style: style.sm.copyWith(
                          color: const Color(0xB3FFFFFF),
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                      TextSpan(
                        text: prompt,
                        style: style.sm.copyWith(
                          color: const Color(0xFFFFFFFF),
                        ),
                      ),
                    ],
                  ),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              const SizedBox(width: 8),
              Container(
                width: 32,
                height: 32,
                decoration: const BoxDecoration(
                  color: Color(0x26FFFFFF),
                  shape: BoxShape.circle,
                ),
                child: const Icon(
                  Icons.arrow_forward,
                  size: 16,
                  color: Color(0xFFFFFFFF),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
