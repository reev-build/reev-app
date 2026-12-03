import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/mention_types.dart';

/// ADD card (reference: screen recording of the old app, t=126.9-133s,
/// 382x850 px frame measured on a 360pt screen, 1px = 0.94pt, +-1pt).
///
/// Same idiom as the access-mode card: a floating card over a 55% black
/// scrim, appearing within one frame (no slide, no fade ramp). Unlike the
/// plan menu it is full-width (7.5pt side margins) and BOTTOM-ANCHORED:
/// its bottom edge sits 143px (134.8pt) above the screen bottom, just over
/// the composer, and the card grows upward as content loads. The middle
/// region (plugins + sessions) scrolls; the shortcut rows and the search
/// field stay pinned at the card bottom.
///
/// Content is catalog-driven: plugin and session rows come from the
/// [MentionItem] lists the caller supplies (plugins carry
/// MentionItemData.pluginId/icon, disabled rows carry disabledReason). No
/// plugin or session name is hard-coded here.
class AddCard extends StatelessWidget {
  const AddCard({
    super.key,
    required this.plugins,
    required this.sessions,
    this.pluginsLoading = false,
    this.onAttachments,
    this.onPlugin,
    this.onSession,
    this.onShortcut,
    this.searchController,
    this.onSearchChanged,
  });

  final List<MentionItem> plugins;
  final List<MentionItem> sessions;
  final bool pluginsLoading;
  final VoidCallback? onAttachments;
  final ValueChanged<MentionItem>? onPlugin;
  final ValueChanged<MentionItem>? onSession;

  /// @ (context), / (capabilities) and $ (skills) shortcut rows.
  final ValueChanged<MentionCategory>? onShortcut;
  final TextEditingController? searchController;
  final ValueChanged<String>? onSearchChanged;

  /// Bottom edge distance from the screen bottom, measured from the
  /// recording (143px above the composer). Integration may pass the live
  /// composer height + 12.2pt instead.
  static const double bottomOffset = 134.8;

  static const Color _cardColor = Color(0xFF101010);
  static const Color _buttonColor = Color(0xFF252525);
  static const Color _chipColor = Color(0xFF1C1C1C);
  static const Color _dividerColor = Color(0xFF1A1A1A);
  static const Color _labelColor = Color(0xFF878787);
  static const Color _titleColor = Color(0xFFE0E0E0);
  static const Color _descColor = Color(0xFF6E6E6E);
  static const Color _disabledTitle = Color(0xFF666666);
  static const Color _disabledDesc = Color(0xFF555555);
  static const Color _buttonText = Color(0xFFD3D3D3);

  /// Opens the card over the scrim, bottom-anchored. Same instant appear
  /// as the access-mode card (measured <300ms including tap latency; the
  /// visible ramp is one frame).
  static Future<void> show(
    BuildContext context, {
    required List<MentionItem> plugins,
    required List<MentionItem> sessions,
    bool pluginsLoading = false,
    VoidCallback? onAttachments,
    ValueChanged<MentionItem>? onPlugin,
    ValueChanged<MentionItem>? onSession,
    ValueChanged<MentionCategory>? onShortcut,
    double bottomOffset = bottomOffset,
  }) {
    assert(bottomOffset >= 0);
    return showGeneralDialog<void>(
      context: context,
      barrierDismissible: true,
      barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
      barrierColor: const Color(0x8C000000),
      transitionDuration: const Duration(milliseconds: 35),
      pageBuilder: (dialogContext, _, __) => SafeArea(
        child: Align(
          alignment: Alignment.bottomCenter,
          child: Padding(
            padding: EdgeInsets.only(
                left: 7.5, right: 7.5, bottom: bottomOffset),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 487),
              child: AddCard(
                plugins: plugins,
                sessions: sessions,
                pluginsLoading: pluginsLoading,
                onAttachments: onAttachments,
                onPlugin: (m) {
                  Navigator.of(dialogContext).pop();
                  onPlugin?.call(m);
                },
                onSession: (m) {
                  Navigator.of(dialogContext).pop();
                  onSession?.call(m);
                },
                onShortcut: (c) {
                  Navigator.of(dialogContext).pop();
                  onShortcut?.call(c);
                },
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    return Material(
      color: _cardColor,
      borderRadius: BorderRadius.circular(13),
      clipBehavior: Clip.antiAlias,
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        // Header.
        Padding(
          padding: const EdgeInsets.fromLTRB(20.7, 15.1, 20.7, 9.4),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: BidiText(s.t('addTitle'),
                style: const TextStyle(
                    fontSize: 10.4,
                    fontWeight: FontWeight.w600,
                    letterSpacing: 0.8,
                    color: Color(0xFF858585))),
          ),
        ),
        // Attachments button.
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 7.5),
          child: InkWell(
            key: const Key('add-attachments'),
            onTap: onAttachments,
            borderRadius: BorderRadius.circular(9.4),
            child: Container(
              height: 32,
              decoration: BoxDecoration(
                  color: _buttonColor,
                  borderRadius: BorderRadius.circular(9.4)),
              child: Row(children: [
                const SizedBox(width: 19.8),
                const Icon(Icons.attach_file,
                    size: 15, color: _buttonText),
                const SizedBox(width: 10),
                BidiText(s.t('addAttachments'),
                    style: const TextStyle(
                        fontSize: 14.1,
                        fontWeight: FontWeight.w600,
                        color: _buttonText)),
              ]),
            ),
          ),
        ),
        const SizedBox(height: 7.5),
        // Scrollable middle: plugins + sessions.
        Flexible(
          child: Scrollbar(
            child: SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _sectionLabel(s.t('addPlugins')),
                  if (pluginsLoading)
                    Padding(
                      padding: const EdgeInsets.fromLTRB(25.4, 7.5, 25.4, 11.3),
                      child: Row(children: [
                        const Icon(Icons.auto_awesome,
                            size: 13, color: Color(0xFF7A7A7A)),
                        const SizedBox(width: 8),
                        BidiText(s.t('mentionLoading'),
                            style: const TextStyle(
                                fontSize: 12.2,
                                color: Color(0xFF7A7A7A))),
                      ]),
                    )
                  else
                    for (final p in plugins) _pluginRow(p),
                  if (sessions.isNotEmpty) ...[
                    _sectionLabel(s.t('addSessions')),
                    for (final sn in sessions) _sessionRow(sn),
                  ],
                ],
              ),
            ),
          ),
        ),
        // Shortcut rows: @ and / side by side, $ on its own row.
        Padding(
          padding: const EdgeInsets.fromLTRB(20.7, 11.3, 20.7, 5.6),
          child: Row(children: [
            _shortcut(MentionCategory.files, '@', s.t('addContext')),
            const SizedBox(width: 24),
            _shortcut(
                MentionCategory.commands, '/', s.t('addCapabilities')),
          ]),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(20.7, 5.6, 20.7, 11.3),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: _shortcut(
                MentionCategory.skills, r'$', s.t('addSkills')),
          ),
        ),
        const Divider(height: 1, thickness: 1, color: _dividerColor),
        // Search field (pinned).
        Padding(
          padding: const EdgeInsets.fromLTRB(20.7, 0, 20.7, 7.5),
          child: SizedBox(
            height: 33.9,
            child: Row(children: [
              const Icon(Icons.search, size: 12.2, color: _descColor),
              const SizedBox(width: 8),
              Expanded(
                child: TextField(
                  key: const Key('add-search'),
                  controller: searchController,
                  onChanged: onSearchChanged,
                  style: const TextStyle(
                      fontSize: 11.8, color: _titleColor),
                  decoration: InputDecoration(
                    isCollapsed: true,
                    border: InputBorder.none,
                    hintText: s.t('addSearchHint'),
                    hintStyle: const TextStyle(
                        fontSize: 11.8, color: _descColor),
                  ),
                ),
              ),
            ]),
          ),
        ),
      ]),
    );
  }

  Widget _sectionLabel(String text) => Padding(
        padding: const EdgeInsets.fromLTRB(17.9, 11.3, 17.9, 7.5),
        child: BidiText(text,
            style: const TextStyle(
                fontSize: 10.4,
                fontWeight: FontWeight.w600,
                letterSpacing: 1.2,
                color: _labelColor)),
      );

  Widget _pluginRow(MentionItem m) {
    final disabled = m.disabled;
    return InkWell(
      key: Key('add-plugin-${m.id}'),
      onTap: disabled || onPlugin == null ? null : () => onPlugin!(m),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(25.4, 0, 25.4, 0),
        child: SizedBox(
          height: 36.3,
          child: Row(children: [
            _pluginIcon(m),
            const SizedBox(width: 11.3),
            Expanded(
              child: Text.rich(
                TextSpan(children: [
                  TextSpan(
                      text: m.displayLabel ?? m.label,
                      style: TextStyle(
                          fontSize: 13.2,
                          fontWeight: FontWeight.w600,
                          color: disabled ? _disabledTitle : _titleColor)),
                  if (m.description.isNotEmpty)
                    TextSpan(
                        text: '  ${m.description}',
                        style: TextStyle(
                            fontSize: 10.8,
                            color:
                                disabled ? _disabledDesc : _descColor)),
                ]),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
          ]),
        ),
      ),
    );
  }

  Widget _pluginIcon(MentionItem m) {
    final url = m.data?.icon;
    return ClipRRect(
      borderRadius: BorderRadius.circular(4.7),
      child: SizedBox(
        width: 18.8,
        height: 18.8,
        child: url != null
            ? Image.network(url,
                fit: BoxFit.cover,
                errorBuilder: (_, __, ___) => _iconFallback(m))
            : _iconFallback(m),
      ),
    );
  }

  Widget _iconFallback(MentionItem m) => Container(
        color: const Color(0xFF2A2A2A),
        alignment: Alignment.center,
        child: BidiText(
            (m.displayLabel ?? m.label).characters.first.toUpperCase(),
            style: const TextStyle(
                fontSize: 10, color: Color(0xFF9A9A9A))),
      );

  Widget _sessionRow(MentionItem m) => InkWell(
        key: Key('add-session-${m.id}'),
        onTap: onSession == null ? null : () => onSession!(m),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 25.4),
          child: SizedBox(
            height: 31,
            child: Row(children: [
              const Icon(Icons.chat_bubble_outline,
                  size: 15, color: _descColor),
              const SizedBox(width: 11.3),
              Expanded(
                child: BidiText(m.displayLabel ?? m.label,
                    style: const TextStyle(
                        fontSize: 12.2, color: _titleColor),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis),
              ),
              if (m.description.isNotEmpty)
                BidiText(m.description,
                    style: const TextStyle(
                        fontSize: 9.4,
                        fontFamily: 'monospace',
                        color: Color(0xFF5A5A5A)),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis),
            ]),
          ),
        ),
      );

  Widget _shortcut(MentionCategory c, String glyph, String label) =>
      InkWell(
        key: Key('add-shortcut-${c.name}'),
        onTap: onShortcut == null ? null : () => onShortcut!(c),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          Container(
            width: 20.7,
            height: 20.7,
            alignment: Alignment.center,
            decoration: BoxDecoration(
                color: _chipColor,
                borderRadius: BorderRadius.circular(5.6)),
            child: BidiText(glyph,
                style: const TextStyle(
                    fontSize: 11.3, color: Color(0xFF8A8A8A))),
          ),
          const SizedBox(width: 7.5),
          BidiText(label,
              style: const TextStyle(
                  fontSize: 11.8, color: Color(0xFF9A9A9A))),
        ]),
      );
}
