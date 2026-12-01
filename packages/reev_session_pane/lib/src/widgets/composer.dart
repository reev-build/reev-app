import 'package:material_ui/material_ui.dart';
import '../interfaces/controller.dart';
import '../l10n/strings.dart';
import '../model/state.dart';
import 'package:reev_design/reev_design.dart';
import 'pane_glass.dart';
import 'pane_header.dart';
import 'access_mode_menu.dart';

/// Composer. Chips live in a strip ABOVE the text field (not inline spans), so
/// IME composing regions (Arabic/Gboard predictions) are never rewritten.
/// Text size is >= 16 to avoid input zoom, send button is 48dp.
class Composer extends StatefulWidget {
  const Composer({
    super.key,
    required this.enabled,
    required this.running,
    required this.mode,
    required this.onSend,
    required this.onStop,
    required this.onModeChanged,
    this.modelLabel,
    this.contextUsage,
    this.chipSource,
  });
  final bool enabled;
  final bool running;
  final ApprovalMode mode;
  final Future<void> Function(String text, List<ComposerChip> chips) onSend;
  final VoidCallback onStop;
  final ValueChanged<ApprovalMode> onModeChanged;
  final String? modelLabel;
  final double? contextUsage;
  final ChipSource? chipSource;
  @override
  State<Composer> createState() => ComposerState();
}

class ComposerState extends State<Composer> {
  final _ctl = TextEditingController();
  final _chips = <ComposerChip>[];
  bool get _canSend => widget.enabled && _ctl.text.trim().isNotEmpty;

  void addChip(ComposerChip c) {
    if (_chips.any((x) => x.id == c.id)) return;
    setState(() => _chips.add(c));
  }

  Future<void> _send() async {
    if (!_canSend) return;
    // Never touch composing text mid-IME: only send when composing is empty.
    if (_ctl.value.composing.isValid && !_ctl.value.composing.isCollapsed) return;
    final text = _ctl.text.trim();
    final chips = List<ComposerChip>.of(_chips);
    _ctl.clear();
    setState(_chips.clear);
    await widget.onSend(text, chips);
  }

  @override
  void dispose() {
    _ctl.dispose();
    super.dispose();
  }

  String _modeLabel(PaneStrings s) => switch (widget.mode) {
        ApprovalMode.normal => s.t('default'),
        ApprovalMode.guarded => s.t('guarded'),
        ApprovalMode.plan => s.t('plan'),
        ApprovalMode.twop => s.t('twop'),
        ApprovalMode.yolo => s.t('yolo'),
      };

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final colors = context.colors;
    final fg = colors.foreground;
    final compact = MediaQuery.sizeOf(context).width < 420;
    return Padding(
      padding: EdgeInsets.fromLTRB(
          8, 4, 8, MediaQuery.paddingOf(context).bottom + 12),
      child: PaneCard(
        key: const Key('glass-composer'),
        shadow: false,
        flat: true,
        radius: 24,
        padding: const EdgeInsetsDirectional.fromSTEB(8, 7, 9, 9),
        child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
          if (_chips.isNotEmpty)
            SizedBox(
              height: 44,
              child: ListView(
                key: const Key('chip-strip'),
                scrollDirection: Axis.horizontal,
                children: [
                  for (final c in _chips)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(end: 6),
                      child: InputChip(
                        key: Key('chip-${c.id}'),
                        label: Text(c.label),
                        deleteButtonTooltipMessage: s.t('removeChip'),
                        onDeleted: () => setState(() => _chips.remove(c)),
                      ),
                    ),
                ],
              ),
            ),
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 40),
            child: TextField(
              key: const Key('composer-field'),
              controller: _ctl,
              enabled: widget.enabled,
              minLines: 1,
              maxLines: 8,
              keyboardType: TextInputType.multiline,
              textInputAction: TextInputAction.newline,
              textDirection: null, // auto per content (bidi)
              style: TextStyle(fontSize: 15, height: 20 / 15, color: fg),
              onChanged: (_) => setState(() {}),
              decoration: InputDecoration(
                isCollapsed: true,
                hintText: widget.enabled ? s.t('hint') : s.t('readOnly'),
                hintStyle: TextStyle(fontSize: 15, height: 20 / 15, color: colors.foregroundSubtlest),
                filled: false,
                border: InputBorder.none,
                enabledBorder: InputBorder.none,
                disabledBorder: InputBorder.none,
                focusedBorder: InputBorder.none,
                contentPadding: const EdgeInsets.fromLTRB(0.5, 2.5, 0, 19.5),
              ),
            ),
          ),
          const SizedBox(height: 6),
          Row(children: [
            const SizedBox(width: 8),
            SizedBox(
              width: 30,
              height: 40,
              child: IconButton(
                key: const Key('attach'),
                tooltip: s.t('attach'),
                padding: EdgeInsets.zero,
                onPressed: widget.enabled ? () {} : null,
                icon: PaneGlyphIcon(PaneGlyph.plus, size: 20, color: fg),
              ),
            ),
            const SizedBox(width: 17),
            _lf(compact,
              child: Align(
                widthFactor: compact ? 1 : null,
                alignment: AlignmentDirectional.centerStart,
                child: AccessModeDropdown(
                key: const Key('mode-chip'),
                current: widget.mode,
                onSelected: widget.onModeChanged,
                enabled: widget.enabled,
                tooltip: s.t('mode'),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 40),
                  child: Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 8),
                    child: Row(mainAxisSize: MainAxisSize.min, children: [
                      Semantics(label: _modeLabel(s), child: PaneGlyphIcon(PaneGlyph.hand, size: 17, color: fg)),
                      if (!compact) ...[
                        const SizedBox(width: 6),
                        Flexible(
                          child: Text(_modeLabel(s),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(fontSize: 13, color: fg)),
                        ),
                        Icon(Icons.expand_more, size: 16, color: fg),
                      ],
                    ]),
                  ),
                ),
              ),
            ),
            ),
            Expanded(
              flex: 2,
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  if (widget.contextUsage != null)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(end: 27),
                      child: SizedBox(
                        key: const Key('context-ring'),
                        width: 14,
                        height: 14,
                        child: CircularProgressIndicator(
                            value: widget.contextUsage,
                            strokeWidth: 1.25,
                            backgroundColor: colors.border,
                            color: colors.foregroundSubtlest.withValues(alpha: 0.7)),
                      ),
                    ),
                  if (widget.modelLabel != null)
                    Flexible(
                      child: Padding(
                        padding: const EdgeInsetsDirectional.only(end: 12),
                        child: Row(mainAxisSize: MainAxisSize.min, children: [
                          Flexible(
                            child: Text.rich(
                              TextSpan(children: [
                                TextSpan(text: widget.modelLabel!, style: TextStyle(color: fg)),
                                TextSpan(text: ' ${s.t('on')}', style: TextStyle(color: colors.foregroundSubtlest)),
                              ]),
                              key: const Key('model-label'),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(fontSize: 13, color: colors.foregroundSubtle),
                            ),
                          ),
                          const SizedBox(width: 1),
                          Icon(Icons.expand_more, size: 16, color: colors.foregroundSubtle),
                        ]),
                      ),
                    ),
                ]),
              ),
            ),
            _SendButton(
              key: Key(widget.running ? 'stop' : 'send'),
              tooltip: widget.running ? s.t('stop') : s.t('send'),
              icon: widget.running ? Icons.stop : Icons.arrow_upward,
              onTap: widget.running ? widget.onStop : (_canSend ? _send : null),
            ),
          ]),
        ]),
      ),
    );
  }
}

/// 42px circle with a soft glow inside a 44px touch target. Fill = primary,
/// 50% opacity when disabled.
class _SendButton extends StatelessWidget {
  const _SendButton({super.key, required this.tooltip, required this.icon, this.onTap});
  final String tooltip;
  final IconData icon;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Tooltip(
      message: tooltip,
      child: InkResponse(
        onTap: onTap,
        radius: 22,
        child: Opacity(
          opacity: onTap == null ? 0.5 : 1,
          child: SizedBox(
            width: 44,
            height: 44,
            child: Center(
              child: Stack(clipBehavior: Clip.none, alignment: Alignment.center, children: [
                // soft glow: radial fade, no hard edge and no blur layer
                OverflowBox(
                  maxWidth: 52,
                  maxHeight: 52,
                  child: Container(
                  width: 52,
                  height: 52,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    gradient: RadialGradient(
                      colors: [c.primary.withValues(alpha: 0.2), c.primary.withValues(alpha: 0)],
                      stops: const [0.74, 1],
                    ),
                  ),
                  ),
                ),
                Container(
                  width: 42,
                  height: 42,
                  decoration: BoxDecoration(color: c.primary, shape: BoxShape.circle),
                  child: Icon(icon, size: 20, color: c.primaryForeground),
                ),
              ]),
            ),
          ),
        ),
      ),
    );
  }
}

Widget _lf(bool compact, {required Widget child}) =>
    compact ? child : Flexible(flex: 4, child: child);
