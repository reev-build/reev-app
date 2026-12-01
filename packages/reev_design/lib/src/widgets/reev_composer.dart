import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_spacing.dart';
import 'reev_chip.dart';
import 'reev_glass.dart';
import 'reev_pill_list.dart';

/// Atomic chip inside composer text.
class ReevComposerChip {
  const ReevComposerChip({required this.kind, required this.label, this.id});
  final ReevChipKind kind;
  final String label;

  /// Caller's stable id (file path, skill id, ...).
  final String? id;

  String get trigger => switch (kind) {
    ReevChipKind.command => '/',
    ReevChipKind.skill => r'$',
    _ => '@',
  };
}

/// Text controller where each chip is ONE private-use code unit in the text,
/// rendered as a WidgetSpan. One code unit means: the caret can never land
/// inside a chip, backspace deletes the whole chip, and platform IME
/// composition (Arabic, CJK) sees ordinary text everywhere else.
class ReevComposerController extends TextEditingController {
  ReevComposerController({super.text});

  static const int _base = 0xE000; // Unicode private use area
  static const int _max = 0xF8FF;
  final Map<int, ReevComposerChip> _chips = {};
  int _next = _base;

  /// Inserts [chip] replacing [start, end) (a typed "@que" token) followed
  /// by a space, and moves the caret after it.
  void insertChip(ReevComposerChip chip, {int? start, int? end}) {
    if (_next > _max) throw StateError('too many chips in one draft');
    final code = _next++;
    _chips[code] = chip;
    final s = start ?? selection.start.clamp(0, text.length);
    final e = end ?? selection.end.clamp(0, text.length);
    final ins = '${String.fromCharCode(code)} ';
    value = TextEditingValue(
      text: text.replaceRange(s, e, ins),
      selection: TextSelection.collapsed(offset: s + ins.length),
    );
  }

  /// Chips still present in the text, in order.
  List<ReevComposerChip> get chips => [
    for (final r in text.runes)
      if (_chips.containsKey(r)) _chips[r]!,
  ];

  /// Text for sending/persisting: chips expand to "trigger+label".
  String get plainText {
    final b = StringBuffer();
    for (final r in text.runes) {
      final c = _chips[r];
      b.write(c == null ? String.fromCharCode(r) : '${c.trigger}${c.label}');
    }
    return b.toString();
  }

  @override
  TextSpan buildTextSpan({
    required BuildContext context,
    TextStyle? style,
    required bool withComposing,
  }) {
    if (_chips.isEmpty || !text.runes.any(_chips.containsKey)) {
      return super.buildTextSpan(
        context: context,
        style: style,
        withComposing: withComposing,
      );
    }
    final spans = <InlineSpan>[];
    final buf = StringBuffer();
    void flush() {
      if (buf.isNotEmpty) {
        spans.add(TextSpan(text: buf.toString()));
        buf.clear();
      }
    }

    for (final r in text.runes) {
      final chip = _chips[r];
      if (chip == null) {
        buf.writeCharCode(r);
      } else {
        flush();
        spans.add(
          WidgetSpan(
            alignment: PlaceholderAlignment.middle,
            child: ReevChip(kind: chip.kind, label: chip.label),
          ),
        );
      }
    }
    flush();
    return TextSpan(style: style, children: spans);
  }

  /// The "@query" / "/query" token ending at the caret, or null.
  ({String trigger, String query, int start, int end})? activeToken() {
    final sel = selection;
    if (!sel.isValid || !sel.isCollapsed) return null;
    final end = sel.baseOffset;
    var i = end;
    while (i > 0) {
      final ch = text[i - 1];
      if (ch == ' ' || ch == '\n') break;
      i--;
    }
    if (i >= end) return null;
    final tok = text.substring(i, end);
    // Original (activePromptInputToken / slashCommands.ts): `@` and `$` start
    // after whitespace anywhere; `/` only at the start of a line.
    if (tok[0] != '@' && tok[0] != r'$' && tok[0] != '/') return null;
    if (tok[0] == '/' && i > 0 && text[i - 1] != '\n') return null;
    if (tok.codeUnits.any((u) => u >= _base && u <= _max)) return null;
    return (trigger: tok[0], query: tok.substring(1), start: i, end: end);
  }
}

class ReevSuggestion {
  const ReevSuggestion({
    required this.chip,
    this.subtitle,
    this.group,
    this.enabled = true,
  });
  final ReevComposerChip chip;
  final String? subtitle;

  /// Section title (Plugins, Files, ...); consecutive items share a header.
  final String? group;
  final bool enabled;
}

/// Composer (foundations 5.3): multiline field with inline atomic chips,
/// @-mention / slash popup, attach and send/stop buttons. Enter inserts a
/// newline (mobile); sending is the explicit button. Input font is >= 16
/// (mobileInputSafe). All labels are passed in (localized by the app).
class ReevComposer extends StatefulWidget {
  const ReevComposer({
    super.key,
    required this.controller,
    required this.hint,
    required this.sendLabel,
    required this.stopLabel,
    required this.attachLabel,
    this.onSend,
    this.onStop,
    this.onAttach,
    this.running = false,
    this.suggestionsFor,
    this.toolbar = const [],
    this.focusNode,
    this.maxLines = 8,
    this.attachments,
    this.onContentInserted,
    this.allowedMimeTypes = const [
      'image/png',
      'image/jpeg',
      'image/gif',
      'image/webp',
    ],
  });

  final ReevComposerController controller;
  final String hint;
  final String sendLabel;
  final String stopLabel;
  final String attachLabel;
  final VoidCallback? onSend;
  final VoidCallback? onStop;
  final VoidCallback? onAttach;
  final bool running;

  /// Suggestions for the active "@" or "/" token. Return empty to hide.
  final List<ReevSuggestion> Function(String trigger, String query)?
  suggestionsFor;

  /// Extra toolbar widgets (model menu, effort selector...), before send.
  final List<Widget> toolbar;
  final FocusNode? focusNode;
  final int maxLines;

  /// Pending attachments strip (see ReevAttachmentStrip), shown above the field.
  final Widget? attachments;

  /// Called when the keyboard / paste menu inserts rich content (images from
  /// Gboard, clipboard images on Android). Ignored when null. Text paste is
  /// handled by the field itself; file-clipboard paste needs a platform
  /// plugin in the app, which should feed the same attachments list.
  final ValueChanged<KeyboardInsertedContent>? onContentInserted;
  final List<String> allowedMimeTypes;

  @override
  State<ReevComposer> createState() => _ReevComposerState();
}

class _ReevComposerState extends State<ReevComposer> {
  List<ReevSuggestion> _sugg = const [];
  int _sel = 0;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onChanged);
  }

  @override
  void didUpdateWidget(ReevComposer old) {
    super.didUpdateWidget(old);
    if (old.controller != widget.controller) {
      old.controller.removeListener(_onChanged);
      widget.controller.addListener(_onChanged);
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onChanged);
    super.dispose();
  }

  void _onChanged() {
    final tok = widget.controller.activeToken();
    final next = (tok == null || widget.suggestionsFor == null)
        ? const <ReevSuggestion>[]
        : widget.suggestionsFor!(tok.trigger, tok.query);
    if (next.length != _sugg.length || next.isNotEmpty) {
      setState(() {
        _sugg = next;
        final first = next.indexWhere((e) => e.enabled);
        _sel = first < 0 ? 0 : first;
      });
    } else {
      setState(() {}); // send button enabled-state follows text
    }
  }

  void _move(int delta) {
    if (_sugg.isEmpty) return;
    var i = _sel;
    for (var n = 0; n < _sugg.length; n++) {
      i = (i + delta + _sugg.length) % _sugg.length;
      if (_sugg[i].enabled) break;
    }
    setState(() => _sel = i);
  }

  void _pick(ReevSuggestion s) {
    if (!s.enabled) return;
    final tok = widget.controller.activeToken();
    widget.controller.insertChip(s.chip, start: tok?.start, end: tok?.end);
    setState(() => _sugg = const []);
  }

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final empty = widget.controller.text.trim().isEmpty;
    final canSend = !empty && widget.onSend != null;
    final fieldWidget = CallbackShortcuts(
      bindings: {
        if (_sugg.isNotEmpty) ...{
          const SingleActivator(LogicalKeyboardKey.arrowDown): () => _move(1),
          const SingleActivator(LogicalKeyboardKey.arrowUp): () => _move(-1),
          const SingleActivator(LogicalKeyboardKey.enter): () =>
              _pick(_sugg[_sel]),
          const SingleActivator(LogicalKeyboardKey.tab): () =>
              _pick(_sugg[_sel]),
        },
        // Esc closes the suggestion popup first, else stops
        // generation (checklist C2).
        const SingleActivator(LogicalKeyboardKey.escape): () {
          if (_sugg.isNotEmpty) {
            setState(() => _sugg = const []);
          } else if (widget.running) {
            widget.onStop?.call();
          }
        },
      },
      child: TextField(
        controller: widget.controller,
        contentInsertionConfiguration: widget.onContentInserted == null
            ? null
            : ContentInsertionConfiguration(
                allowedMimeTypes: widget.allowedMimeTypes,
                onContentInserted: widget.onContentInserted!,
              ),
        focusNode: widget.focusNode,
        minLines: 1,
        maxLines: widget.maxLines,
        keyboardType: TextInputType.multiline,
        textInputAction: TextInputAction.newline,
        style: typography.mobileInputSafe.copyWith(color: colors.foreground),
        cursorColor: colors.brand,
        decoration: InputDecoration(
          isCollapsed: true,
          border: InputBorder.none,
          hintText: widget.hint,
          hintStyle: typography.mobileInputSafe.copyWith(
            color: colors.foregroundSubtle,
          ),
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
          ),
          contentPadding: const EdgeInsetsDirectional.symmetric(
            vertical: ReevSpacing.s2,
          ),
        ),
      ),
    );
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_sugg.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(bottom: ReevSpacing.s2),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 220),
              // One compact strip per suggestion, no card or dividers.
              child: ListView(
                shrinkWrap: true,
                padding: EdgeInsets.zero,
                children: [
                  for (var i = 0; i < _sugg.length; i++) ...[
                    if (_sugg[i].group != null &&
                        (i == 0 || _sugg[i - 1].group != _sugg[i].group))
                      ReevPillList(label: _sugg[i].group, children: const []),
                    _SuggRow(
                      s: _sugg[i],
                      selected: i == _sel,
                      onTap: _sugg[i].enabled ? () => _pick(_sugg[i]) : null,
                    ),
                  ],
                ],
              ),
            ),
          ),
        ReevFakeGlass(
          borderRadius: context.shape.x3lRadius,
          padding: const EdgeInsetsDirectional.fromSTEB(
            ReevSpacing.s3,
            ReevSpacing.s2,
            ReevSpacing.s2,
            ReevSpacing.s1,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (widget.attachments != null) widget.attachments!,
              fieldWidget,
              Row(
                children: [
                  Semantics(
                    button: true,
                    label: widget.attachLabel,
                    excludeSemantics: true,
                    child: InkWell(
                      onTap: widget.onAttach,
                      borderRadius: context.shape.xlRadius,
                      child: SizedBox(
                        width: ReevSpacing.minTouchTarget,
                        height: ReevSpacing.minTouchTarget,
                        child: Icon(Icons.add, color: colors.foregroundSubtle),
                      ),
                    ),
                  ),
                  Expanded(
                    child: Row(
                      children: [
                        for (final t in widget.toolbar) Flexible(child: t),
                      ],
                    ),
                  ),
                  _SendStop(
                    running: widget.running,
                    enabled: widget.running ? widget.onStop != null : canSend,
                    onPressed: widget.running ? widget.onStop : widget.onSend,
                    label: widget.running ? widget.stopLabel : widget.sendLabel,
                  ),
                ],
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _SendStop extends StatelessWidget {
  const _SendStop({
    required this.running,
    required this.enabled,
    required this.onPressed,
    required this.label,
  });
  final bool running;
  final bool enabled;
  final VoidCallback? onPressed;
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Semantics(
      button: true,
      enabled: enabled,
      label: label,
      excludeSemantics: true,
      child: InkWell(
        onTap: enabled ? onPressed : null,
        customBorder: const CircleBorder(),
        child: SizedBox(
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: Opacity(
              opacity: enabled ? 1 : 0.4,
              child: Container(
                width: 36,
                height: 36,
                decoration: BoxDecoration(
                  color: running ? colors.destructive : colors.primary,
                  shape: BoxShape.circle,
                ),
                // Up arrow: direction-neutral, so no RTL mirroring needed.
                child: Icon(
                  running ? Icons.stop_rounded : Icons.arrow_upward,
                  size: 20,
                  color: running
                      ? colors.destructiveForeground
                      : colors.primaryForeground,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

IconData _chipIcon(ReevChipKind k) => switch (k) {
  ReevChipKind.file => Icons.insert_drive_file_outlined,
  ReevChipKind.skill => Icons.auto_awesome,
  ReevChipKind.command => Icons.terminal,
  ReevChipKind.subagent => Icons.smart_toy_outlined,
  ReevChipKind.session => Icons.forum_outlined,
  ReevChipKind.plugin => Icons.extension_outlined,
};

/// One compact option strip for the suggestion popup: 36 visual, 44 hit,
/// icon + name + (muted) description on a single line.
class _SuggRow extends StatelessWidget {
  const _SuggRow({
    required this.s,
    required this.selected,
    required this.onTap,
  });
  final ReevSuggestion s;
  final bool selected;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final shape = context.shape;
    return Semantics(
      button: true,
      enabled: onTap != null,
      selected: selected,
      label: s.chip.label,
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: onTap,
        child: ConstrainedBox(
          constraints: const BoxConstraints(
            minHeight: ReevSpacing.minTouchTarget,
          ),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: ReevFakeGlass(
              borderRadius: shape.fullRadius,
              child: Container(
                height: 36,
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s3,
                ),
                decoration: selected
                    ? BoxDecoration(
                        borderRadius: shape.fullRadius,
                        border: Border.all(color: colors.brand, width: 1.5),
                      )
                    : null,
                child: Row(
                  children: [
                    Icon(
                      _chipIcon(s.chip.kind),
                      size: 16,
                      color: colors.foregroundSubtle,
                    ),
                    const SizedBox(width: ReevSpacing.s2),
                    Text(
                      s.chip.label,
                      maxLines: 1,
                      style: type.sm.copyWith(
                        color: onTap == null
                            ? colors.foregroundSubtle
                            : colors.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    if (s.subtitle != null) ...[
                      const SizedBox(width: ReevSpacing.s2),
                      Expanded(
                        child: Text(
                          s.subtitle!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: type.sm.copyWith(
                            color: colors.foregroundSubtle,
                          ),
                        ),
                      ),
                    ] else
                      const Spacer(),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
