import 'dart:math' as math;

import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi.dart';
import '../tokens/reev_spacing.dart';
import 'reev_chip.dart';
import 'reev_glass.dart';
import 'reev_motion_widgets.dart';
import 'reev_pill_list.dart';
import '../tokens/reev_legible.dart';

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
    // `#` is the reference's session trigger (MentionPlugin.tsx:176-177): a
    // mention of a chat, not of a file or a plugin.
    if (tok[0] != '@' && tok[0] != r'$' && tok[0] != '/' && tok[0] != '#') {
      return null;
    }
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
    this.leading,
  });
  final ReevComposerChip chip;
  final String? subtitle;

  /// Section title (Plugins, Files, ...); consecutive items share a header.
  final String? group;
  final bool enabled;

  /// Replaces the kind icon (e.g. a colored file-type glyph). Sized 16x16 by
  /// the row and excluded from semantics; the label carries the meaning.
  final Widget? leading;
}

/// One footer hint under the suggestion list: a trigger glyph ("@", "/",
/// "\$") and its localized label. Strings come from the app (ScreensL10n).
class ReevSuggestionHint {
  const ReevSuggestionHint({required this.trigger, required this.label});
  final String trigger;
  final String label;
}

/// Composer (foundations 5.3): multiline field with inline atomic chips,
/// @-mention / slash popup, attach and send/stop buttons. Enter inserts a
/// newline (mobile); sending is the explicit button. Input font is >= 16
/// (mobileInputSafe). All labels are passed in (localized by the app).
/// Flat card override for one screen (the phone home): a literal fill, radius,
/// optional hairline border and padding instead of the glass card.
class ReevComposerCardStyle {
  const ReevComposerCardStyle({
    required this.fill,
    required this.radius,
    this.border,
    this.padding,
    this.minHeight,
    this.innerFill,
    this.innerBorder,
    this.innerPadding,
    this.innerTopRadius,
    this.fieldFontSize,
    this.fieldLineHeight,
    this.hintColor,
    this.fieldInset = 0,
    this.fieldToToolbar = 0,
    this.sendDiameter,
    this.sendFill,
    this.sendIconColor,
    this.sendIconSize,
    this.plusSize,
    this.toolbarTextColor,
    this.toolbarDimColor,
    this.toolbarFontSize,
    this.sendActiveFill,
    this.sendActiveIconColor,
    this.stopFill,
    this.stopIconColor,
    this.stopIconSize,
    this.compactModelGlyph = false,
  });

  /// Old-app conversation toolbar: the model control is only the cube glyph
  /// plus a green bar (no name, no thought label), ring and cube sit at the
  /// end of the row.
  final bool compactModelGlyph;
  /// Stop button while running (old app conversation: dark disc, light
  /// rounded square). Null fill keeps the destructive-red stop.
  final Color? stopFill, stopIconColor;
  final double? stopIconSize;
  /// Send circle once there is something to send (old app: white, black arrow).
  final Color? sendActiveFill, sendActiveIconColor;
  /// Toolbar model switcher text: name colour, dim (thought level, chevron).
  final Color? toolbarTextColor, toolbarDimColor;
  final double? toolbarFontSize;
  /// Top corner radius of the inner input box (bottom follows [radius]).
  final double? innerTopRadius;

  /// Field text size / line-height multiplier / hint colour (null = ambient).
  final double? fieldFontSize, fieldLineHeight;
  final Color? hintColor;

  /// Extra start inset of the field, gap between field and toolbar.
  final double fieldInset, fieldToToolbar;

  /// Send circle and plus glyph geometry (null = default). The 48dp tap box
  /// stays around a smaller circle.
  final double? sendDiameter, sendIconSize, plusSize;
  final Color? sendFill, sendIconColor;
  final Color fill;
  final Color? innerFill;
  final Color? innerBorder;
  final EdgeInsetsGeometry? innerPadding;
  final double radius;
  final Color? border;
  final EdgeInsetsGeometry? padding;
  final double? minHeight;
}

class ReevComposer extends StatefulWidget {
  const ReevComposer({
    super.key,
    required this.controller,
    required this.hint,
    required this.sendLabel,
    required this.stopLabel,
    required this.attachLabel,
    this.onSend,
    this.onSendLongPress,
    this.sendLongPressHint,
    this.onStop,
    this.ownsEscape,
    this.onAttach,
    this.running = false,
    this.focused = false,
    this.readOnly = false,
    this.suggestionsFor,
    this.toolbar = const [],
    this.header,
    this.cardStyle,
    this.sending = false,
    this.footerHints = const [],
    this.footerNote,
    this.focusNode,
    this.maxLines = 8,
    this.maxFieldHeight = 160.0,
    this.attachments,
    this.onContentInserted,
    this.allowSubmitWhenEmpty = false,
    this.promptHistory = const [],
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

  /// Held press on the send button: the phone translation of the reference's
  /// Ctrl/Cmd-at-send delivery inversion (usePrimaryFollowupModifier). Null
  /// when there is nothing to invert, i.e. when no turn is running.
  final VoidCallback? onSendLongPress;

  /// What a held press does, for screen readers. Only read when
  /// [onSendLongPress] is set.
  final String? sendLongPressHint;
  final VoidCallback? onStop;

  /// Escape owned by a surface this composer opened: the "+" action menu is an
  /// OverlayEntry, not a route, so it cannot take the key itself. Return true
  /// when it consumed the press. The reference gives menus and dialogs Escape
  /// before the stop path (v4/composer/escapeStop.ts:2-23, and SessionPane
  /// .tsx:5622-5624 keeps its listener in the bubble phase), so an open menu
  /// swallows the press instead of stopping the turn under it.
  final bool Function()? ownsEscape;
  final VoidCallback? onAttach;
  final bool running;

  /// Whether the field has focus. The card's hairline moves to the focused
  /// input border, the reference's `focus-within` rule (report row 44,
  /// ChatPromptEditor.tsx:424 @82a618d4); nothing else changes, so focus costs
  /// no layout and moves no colour but the border.
  ///
  /// The HOST must supply this: the widget does not watch its own FocusNode,
  /// deliberately, so a screen decides what focus means for its card. The one
  /// production host is reev_composer's view, which follows the field's node
  /// (view.dart, `focused: _focused`). A screen that mounts ReevComposer
  /// directly and leaves this null draws no focus affordance at all, which is
  /// the row-44 defect coming back for that surface.
  final bool focused;

  /// The session refuses input, so the field is not editable and nothing
  /// sends (report row 48). The reference disables the field and the submit
  /// for `mode === "reject"` (ConversationComposer.tsx:3149-3156 @82a618d4) and
  /// puts `remote.conversation.sendUnavailable` in the placeholder
  /// (:3144-3148); the host supplies that sentence as [hint]. Dimming one
  /// button was ours: the field stayed editable with no reason on screen.
  /// Not the app's read-only *session* gate: that one draws no composer at all
  /// (app/test/composer_read_only_test.dart). This one keeps the field on
  /// screen so the reason has somewhere to sit.
  final bool readOnly;

  /// Suggestions for the active "@" or "/" token. Return empty to hide.
  final List<ReevSuggestion> Function(String trigger, String query)?
  suggestionsFor;

  /// Extra toolbar widgets (model menu, effort selector...), before send.
  final List<Widget> toolbar;

  /// Optional row above the field inside the card (project selector).
  final Widget? header;

  /// Flat card override (home screen); null keeps the glass card.
  final ReevComposerCardStyle? cardStyle;

  /// A send is in flight: the send circle shows a spinner instead of the arrow.
  final bool sending;

  /// Hints shown under the suggestion list (trigger + localized label).
  final List<ReevSuggestionHint> footerHints;

  /// Localized line under the hints ("Type to search..."), with an info icon.
  final String? footerNote;
  final FocusNode? focusNode;
  final int maxLines;

  /// The field's ceiling as a height, not a line count (report row 47). The
  /// reference caps the editor at `max-h-40` = 160px with a 40px floor
  /// (LexicalChatInput.tsx:1828); [maxLines] is only the backstop. A line
  /// count scales with the text, so at a larger text scale the field passed
  /// the reference's ceiling and at a smaller one it stopped short of it.
  final double maxFieldHeight;

  /// Pending attachments strip (see ReevAttachmentStrip), shown above the field.
  final Widget? attachments;

  /// Send is allowed with no text when the draft carries something else to
  /// send: an upload, a mention, a code comment. The reference's
  /// allowSubmitWhenEmpty (v4/ConversationComposer.tsx:3157-3166) covers
  /// exactly that, so a file attached alone still has a live send circle.
  final bool allowSubmitWhenEmpty;

  /// Called when the keyboard / paste menu inserts rich content (images from
  /// Gboard, clipboard images on Android). Ignored when null. Text paste is
  /// handled by the field itself; file-clipboard paste needs a platform
  /// plugin in the app, which should feed the same attachments list.
  final ValueChanged<KeyboardInsertedContent>? onContentInserted;
  final List<String> allowedMimeTypes;

  /// Sent prompts, oldest first, for Up/Down recall in the field (the
  /// reference's `promptHistory` entry list, promptHistory.ts:31-79
  /// @82a618d4). A host that keeps the session's own history passes it here;
  /// prompts this composer sends are remembered either way, so recall works
  /// with no host wiring.
  final List<String> promptHistory;

  @override
  State<ReevComposer> createState() => _ReevComposerState();
}

class _ReevComposerState extends State<ReevComposer> {
  List<ReevSuggestion> _sugg = const [];
  int _sel = 0;

  /// Paragraph direction of the typed text (RTL rule 7): first strong
  /// character wins; null = ambient (empty field keeps the hint aligned).
  TextDirection? _dir;

  /// The reference keeps the last 30 sent prompts (promptHistory.ts:1).
  static const int _maxPromptHistory = 30;

  /// Recall cursor: null while the field holds the user's own draft, else the
  /// index of the sent prompt it is showing (the reference's
  /// `historyIndexRef`, LexicalChatInput.tsx:1333-1485).
  int? _histIndex;

  /// Sent prompts, oldest first: the host's list when it passes one, plus
  /// every prompt this composer sends.
  late List<String> _history = _clampHistory(widget.promptHistory);
  late List<String> _hostHistory = List<String>.of(widget.promptHistory);

  static List<String> _clampHistory(List<String> entries) =>
      entries.length <= _maxPromptHistory
          ? List<String>.of(entries)
          : entries.sublist(entries.length - _maxPromptHistory);

  static bool _sameHistory(List<String> a, List<String> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_onChanged);
    _dir = _dirFor(widget.controller.text);
  }

  @override
  void didUpdateWidget(ReevComposer old) {
    super.didUpdateWidget(old);
    if (old.controller != widget.controller) {
      old.controller.removeListener(_onChanged);
      widget.controller.addListener(_onChanged);
      _histIndex = null;
    }
    // A host that owns the history is the source of truth when it changes it;
    // an unchanged list (the same entries rebuilt) keeps what we remembered.
    if (!_sameHistory(_hostHistory, widget.promptHistory)) {
      _hostHistory = List<String>.of(widget.promptHistory);
      _history = _clampHistory(widget.promptHistory);
      _histIndex = null;
    }
  }

  @override
  void dispose() {
    widget.controller.removeListener(_onChanged);
    super.dispose();
  }

  static TextDirection? _dirFor(String text) =>
      text.isEmpty ? null : firstStrongDirection(text);

  void _onChanged() {
    // Return from a soft keyboard is a newline, and only a newline. An IME
    // never delivers Return as a key event: it commits a "\n" through the text
    // channel, where no key binding can see it. This used to take that single
    // newline back and send it, mirroring the reference
    // (LexicalChatInput.tsx:850-855) - which left a phone with no keyboard way
    // to type a multi-line message at all. The newline is kept now: on a phone
    // the send circle is the only way to send. The hardware path is the
    // CallbackShortcuts binding in build (Return sends; Shift, Ctrl and Meta
    // with Return insert a newline), so the rule follows the device actually in
    // use instead of a viewport guess - the reference infers it from
    // isWebRemoteControl (ConversationComposer.tsx:817), which gets a phone
    // with a bluetooth keyboard wrong.
    // Editing a recalled prompt leaves history browsing (the reference's
    // update listener, LexicalChatInput.tsx:1355-1378): the next Up starts
    // again from the newest entry. This sits next to the Return rule above and
    // is not part of it.
    final hi = _histIndex;
    if (hi != null &&
        (hi >= _history.length || widget.controller.text != _history[hi])) {
      _histIndex = null;
    }

    _dir = _dirFor(widget.controller.text);
    final tok = widget.controller.activeToken();
    final next = (tok == null || widget.suggestionsFor == null)
        ? const <ReevSuggestion>[]
        : widget.suggestionsFor!(tok.trigger, tok.query);
    if (next.length != _sugg.length || next.isNotEmpty) {
      setState(() {
        _sugg = next;
        _sel = _defaultIndex(next, tok?.trigger, tok?.query ?? '');
      });
    } else {
      setState(() {}); // send button enabled-state follows text
    }
  }

  /// The row Enter takes first.
  ///
  /// Reference SlashCommandPlugin.tsx:241-248 @82a618d4: the `/` panel's default is the
  /// best fuzzy match across every group, not the first row of the first
  /// group. With `/rev` a command whose description only weakly matches can
  /// sort above the subagent the user meant, and Enter then picks the wrong
  /// thing. Group order stays commands / skills / subagents; only the
  /// selection moves.
  static int _defaultIndex(
    List<ReevSuggestion> items,
    String? trigger,
    String query,
  ) {
    final q = query.trim().toLowerCase();
    if (trigger == '/' && q.isNotEmpty) {
      var best = -1;
      var bestScore = 1 << 30;
      for (var i = 0; i < items.length; i++) {
        if (!items[i].enabled) continue;
        final score = _matchScore(items[i], q);
        if (score != null && score < bestScore) {
          bestScore = score;
          best = i;
        }
      }
      if (best >= 0) return best;
    }
    final first = items.indexWhere((e) => e.enabled);
    return first < 0 ? 0 : first;
  }

  /// Port of scorePromptInputSuggestion (promptInputTriggers.ts:96-118 @82a618d4): the
  /// name carries the score, the description costs 250.
  static int? _matchScore(ReevSuggestion s, String query) {
    final name = _fuzzyScore(s.chip.label, query);
    final description =
        s.subtitle == null ? null : _fuzzyScore(s.subtitle!, query);
    final best = [?name, if (description != null) description + 250];
    if (best.isEmpty) return null;
    best.sort();
    return best.first;
  }

  /// Port of scoreFuzzyMatch (promptInputTriggers.ts:59-95 @82a618d4), the same scale
  /// reev_composer's filterSlashCommands uses.
  static int? _fuzzyScore(String text, String query) {
    final t = text.trim().toLowerCase();
    if (t.isEmpty) return null;
    if (query.isEmpty) return 0;
    if (t.startsWith(query)) return t.length - query.length;
    final at = t.indexOf(query);
    if (at != -1) return 100 + at;
    var score = 200;
    var start = 0;
    for (final ch in query.split('')) {
      final found = t.indexOf(ch, start);
      if (found == -1) return null;
      score += found - start;
      start = found + 1;
    }
    return score + (t.length - query.length);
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

  /// Send from the field: commit an active IME composition, remember the
  /// prompt, then send.
  ///
  /// A soft keyboard keeps the word it is still deciding about in a composing
  /// region: the text is already in the controller, but the IME has not
  /// committed it. Sending without committing hands the platform a message
  /// whose last word is still open, and the IME's own commit then lands on a
  /// field the send has already cleared. Committing here - same text, empty
  /// composing range - is what the platform does for Return in most editors,
  /// and it is why the tap is not swallowed instead: on an Arabic keyboard the
  /// composing region is open on most words, and a send circle that sometimes
  /// does nothing reads as broken.
  ///
  /// Remembering comes after the commit, so history holds the word the person
  /// saw rather than an open composition, and the recall cursor resets because
  /// the field is about to be cleared (appendPromptHistoryEntry,
  /// promptHistory.ts:14-29).
  void _send() {
    final v = widget.controller.value;
    if (v.composing.isValid && !v.composing.isCollapsed) {
      widget.controller.value = TextEditingValue(
        text: v.text,
        selection: v.selection,
      );
    }
    _remember(widget.controller.plainText);
    _histIndex = null;
    widget.onSend?.call();
  }

  void _remember(String prompt) {
    final trimmed = prompt.trim();
    if (trimmed.isEmpty) return;
    // The same prompt twice in a row is remembered once, so Up does not hit
    // the same entry twice; A, B, A still keeps both As (promptHistory.ts:21-23).
    if (_history.isNotEmpty && _history.last.trim() == trimmed) return;
    _history = [..._history, trimmed];
    if (_history.length > _maxPromptHistory) {
      _history = _history.sublist(_history.length - _maxPromptHistory);
    }
  }

  /// Up (-1) and Down (1) over the sent prompts
  /// (navigatePromptHistory, promptHistory.ts:31-79 @82a618d4).
  ///
  /// The key is taken only when the field is empty or already showing an
  /// entry, so a multi-line draft keeps its caret movement
  /// (LexicalChatInput.tsx:1420-1426). Up walks back from the newest and stops
  /// at the oldest; Down walks forward, and past the newest it restores the
  /// empty draft.
  /// Whether Up/Down may take the prompt history right now. The reference only
  /// lets them when the field is empty or it is already walking history
  /// (LexicalChatInput.tsx:1420-1426), so a draft keeps its caret keys.
  bool get _historyNavEnabled =>
      _history.isNotEmpty &&
      (_histIndex != null || widget.controller.text.isEmpty);

  void _historyNav(int direction) {
    if (_history.isEmpty) return;
    if (_histIndex == null && widget.controller.text.isNotEmpty) return;
    final int? next;
    final String value;
    if (direction < 0) {
      next = _histIndex == null
          ? _history.length - 1
          : math.max(_histIndex! - 1, 0);
      value = _history[next];
    } else if (_histIndex == null) {
      next = _history.length - 1;
      value = _history[next];
    } else if (_histIndex! >= _history.length - 1) {
      next = null;
      value = '';
    } else {
      next = _histIndex! + 1;
      value = _history[next];
    }
    setState(() => _histIndex = next);
    widget.controller.value = TextEditingValue(
      text: value,
      selection: TextSelection.collapsed(offset: value.length),
    );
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
    // Row 47: the ceiling is a pixel height, not a line count
    // (LexicalChatInput.tsx:1828 `min-h-10 max-h-40`). The line box is the
    // field's own font size and line height at the current text scale, so the
    // field stops at the same height whatever the scale.
    final fieldStyle = typography.mobileInputSafe.copyWith(
        color: colors.foreground,
        fontSize: widget.cardStyle?.fieldFontSize,
        height: widget.cardStyle?.fieldLineHeight);
    // Measured, not computed from fontSize * height: the font's own ascent and
    // descent decide the line box (16px at 1.4 lays out at 24.3, not 22.4), and
    // a ceiling that is 7px over the reference's is the same bug in a new coat.
    final linePx = (TextPainter(
      text: TextSpan(text: 'X', style: fieldStyle),
      textDirection: TextDirection.ltr,
      textScaler: MediaQuery.textScalerOf(context),
    )..layout())
        .height;
    // The decoration's own vertical padding sits inside the field's height, so
    // the lines get what is left of the ceiling (ReevSpacing.s2 above and
    // below, or none when the old-app card style sets its own inset).
    final fieldPadV =
        widget.cardStyle?.fieldFontSize != null ? 0.0 : ReevSpacing.s2 * 2;
    final cappedLines = ((widget.maxFieldHeight - fieldPadV) / linePx)
        .floor()
        .clamp(1, widget.maxLines);
    final canSend = !widget.readOnly &&
        (!empty || widget.allowSubmitWhenEmpty) &&
        widget.onSend != null;
    final fieldWidget = CallbackShortcuts(
      bindings: {
        if (_sugg.isNotEmpty) ...{
          const SingleActivator(LogicalKeyboardKey.arrowDown): () => _move(1),
          const SingleActivator(LogicalKeyboardKey.arrowUp): () => _move(-1),
          const SingleActivator(LogicalKeyboardKey.enter): () =>
              _pick(_sugg[_sel]),
          const SingleActivator(LogicalKeyboardKey.tab): () =>
              _pick(_sugg[_sel]),
        } else ...{
          // With the popup closed, Up/Down walk the sent prompts (reference
          // PromptHistoryPlugin, LexicalChatInput.tsx:1429-1441), but only
          // when the field is empty or already walking history - the reference
          // declines the arrow otherwise so a multi-line draft keeps its caret
          // movement (LexicalChatInput.tsx:1420-1426). Here the binding itself
          // consumes the key, so the condition has to gate the binding rather
          // than the callback. Modifiers keep their own meaning:
          // SingleActivator matches them exactly, which is the reference's
          // shift/ctrl/meta/alt bail-out.
          if (_historyNavEnabled)
            const SingleActivator(LogicalKeyboardKey.arrowUp): () =>
                _historyNav(-1),
          if (_historyNavEnabled)
            const SingleActivator(LogicalKeyboardKey.arrowDown): () =>
                _historyNav(1),
        },
        // Esc closes the suggestion popup first, else stops
        // generation (checklist C2). A menu the host opened over this field
        // gets the press before either (report row 34).
        const SingleActivator(LogicalKeyboardKey.escape): () {
          if (widget.ownsEscape?.call() ?? false) return;
          if (_sugg.isNotEmpty) {
            setState(() => _sugg = const []);
          } else if (widget.running) {
            widget.onStop?.call();
          }
        },
        // Return submits (reference LexicalChatInput.tsx:850-855). Shift, Ctrl
        // and Meta +Return stay newlines - the reference's
        // `event.shiftKey || event.ctrlKey || event.metaKey` branch - which
        // SingleActivator's exact-modifier matching gives for free. While the
        // suggestion popup is open the binding above owns Return; while a turn
        // runs, or nothing is sendable, no binding exists and Return is a
        // newline, the reference's `submitDisabled || !enterSubmits` branch.
        if (_sugg.isEmpty && canSend && !widget.running)
          const SingleActivator(LogicalKeyboardKey.enter): () => _send(),
      },
      child: TextField(
        controller: widget.controller,
        readOnly: widget.readOnly,
        textDirection: _dir,
        contentInsertionConfiguration: widget.onContentInserted == null
            ? null
            : ContentInsertionConfiguration(
                allowedMimeTypes: widget.allowedMimeTypes,
                onContentInserted: widget.onContentInserted!,
              ),
        focusNode: widget.focusNode,
        minLines: 1,
        maxLines: cappedLines,
        keyboardType: TextInputType.multiline,
        textInputAction: TextInputAction.newline,
        style: fieldStyle,
        cursorColor: colors.brand,
        decoration: InputDecoration(
          isCollapsed: true,
          border: InputBorder.none,
          hintText: widget.hint,
          hintStyle: typography.mobileInputSafe.copyWith(
            color: widget.cardStyle?.hintColor ??
                reevLegibleText(
                  colors.foregroundSubtle,
                  colors.input,
                  colors.foreground,
                ),
            fontSize: widget.cardStyle?.fieldFontSize,
            height: widget.cardStyle?.fieldLineHeight,
          ),
          constraints: widget.cardStyle?.fieldFontSize != null
              ? null
              : const BoxConstraints(minHeight: ReevSpacing.minTouchTarget),
          contentPadding: widget.cardStyle?.fieldFontSize != null
              ? EdgeInsetsDirectional.only(
                  start: widget.cardStyle!.fieldInset)
              : const EdgeInsetsDirectional.symmetric(
                  vertical: ReevSpacing.s2,
                ),
        ),
      ),
    );
    final toolbarRow = Row(
                children: [
                  Semantics(
                    button: true,
                    label: widget.attachLabel,
                    onTap: widget.onAttach,
                    excludeSemantics: true,

                    child: InkWell(
                      onTap: widget.onAttach,
                      borderRadius: context.shape.xlRadius,
                      child: SizedBox(
                        width: ReevSpacing.minTouchTarget,
                        height: ReevSpacing.minTouchTarget,
                        child: Icon(Icons.add,
                            size: widget.cardStyle?.plusSize,
                            color: colors.foregroundSubtle),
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
                    onPressed: widget.running ? widget.onStop : _send,
                    // A running turn turns this button into Stop, so the held
                    // press only exists in the Send state.
                    onLongPress:
                        widget.running ? null : widget.onSendLongPress,
                    longPressHint: widget.sendLongPressHint,
                    label: widget.running ? widget.stopLabel : widget.sendLabel,
                    style: widget.cardStyle,
                    sending: widget.sending,
                  ),
                ],
              );
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_sugg.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(bottom: ReevSpacing.s2),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Flexible(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      // Responsive cap: 380dp or 45% of the screen, scrollable.
                      maxHeight: math.min(
                        380.0,
                        MediaQuery.sizeOf(context).height * 0.45,
                      ),
                    ),
                    // One compact strip per suggestion, no card or dividers.
                    child: ListView(
                      shrinkWrap: true,
                      padding: EdgeInsets.zero,
                      children: [
                        for (var i = 0; i < _sugg.length; i++) ...[
                          if (_sugg[i].group != null &&
                              (i == 0 || _sugg[i - 1].group != _sugg[i].group))
                            ReevPillList(
                              label: _sugg[i].group,
                              children: const [],
                            ),
                          _SuggRow(
                            s: _sugg[i],
                            selected: i == _sel,
                            onTap: _sugg[i].enabled
                                ? () => _pick(_sugg[i])
                                : null,
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
                if (widget.footerHints.isNotEmpty || widget.footerNote != null)
                  _SuggFooter(
                    hints: widget.footerHints,
                    note: widget.footerNote,
                  ),
              ],
            ),
          ),
        _cardWrap(
          context,
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              ..._cardBody(context, field: fieldWidget, toolbar: toolbarRow),
            ],
          ),
        ),
      ],
    );
  }
}

extension on _ReevComposerState {
  /// Card children. Glass card: header, attachments, field, toolbar in a flat
  /// column. Flat card with an inner box: the header sits on the outer card and
  /// the field + toolbar live in the inner rounded box, flush to the card edges.
  List<Widget> _cardBody(BuildContext context,
      {required Widget field, required Widget toolbar}) {
    final st = widget.cardStyle;
    if (st?.innerFill == null) {
      return [
        if (widget.header != null) widget.header!,
        if (widget.attachments != null) widget.attachments!,
        field,
        if (st != null && st.fieldToToolbar > 0) SizedBox(height: st.fieldToToolbar),
        toolbar,
      ];
    }
    return [
      if (widget.header != null) widget.header!,
      Container(
        padding: st!.innerPadding,
        decoration: BoxDecoration(
          color: st.innerFill,
          borderRadius: BorderRadius.only(
            topLeft: Radius.circular(st.innerTopRadius ?? st.radius),
            topRight: Radius.circular(st.innerTopRadius ?? st.radius),
            bottomLeft: Radius.circular(st.radius),
            bottomRight: Radius.circular(st.radius),
          ),
          border: st.innerBorder == null ? null : Border.all(color: st.innerBorder!, width: 1),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (widget.attachments != null) widget.attachments!,
            field,
            if (st.fieldToToolbar > 0) SizedBox(height: st.fieldToToolbar),
            toolbar,
          ],
        ),
      ),
    ];
  }

  Widget _cardWrap(BuildContext context, Widget child) {
    final st = widget.cardStyle;
    if (st == null) {
      return ReevFakeGlass(
        borderColor:
            widget.focused ? context.colors.inputBorderFocused : null,
        borderRadius: context.shape.x3lRadius,
        padding: const EdgeInsetsDirectional.fromSTEB(
          ReevSpacing.s3,
          ReevSpacing.s2,
          ReevSpacing.s2,
          ReevSpacing.s1,
        ),
        child: child,
      );
    }
    return Container(
      constraints: BoxConstraints(minHeight: st.minHeight ?? 0),
      padding: st.padding,
      decoration: BoxDecoration(
        color: st.fill,
        borderRadius: BorderRadius.circular(st.radius),
        border: (widget.focused ? context.colors.inputBorderFocused : st.border)
                    == null
            ? null
            : Border.all(
                color: widget.focused
                    ? context.colors.inputBorderFocused
                    : st.border!,
                width: 1),
      ),
      child: child,
    );
  }
}

class _SendStop extends StatelessWidget {
  const _SendStop({
    required this.running,
    required this.enabled,
    required this.onPressed,
    required this.label,
    this.onLongPress,
    this.longPressHint,
    this.style,
    this.sending = false,
  });
  final VoidCallback? onLongPress;
  final String? longPressHint;
  final bool sending;
  final ReevComposerCardStyle? style;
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
      hint: onLongPress == null ? null : longPressHint,
      onTap: enabled ? onPressed : null,
      excludeSemantics: true,

      child: InkWell(
        onTap: enabled ? onPressed : null,
        onLongPress: enabled ? onLongPress : null,
        customBorder: const CircleBorder(),
        child: SizedBox(
          width: ReevSpacing.minTouchTarget,
          height: ReevSpacing.minTouchTarget,
          child: Center(
            child: Opacity(
              opacity: (enabled || sending) ? 1 : 0.4,
              child: Container(
                width: style?.sendDiameter ?? 36,
                height: style?.sendDiameter ?? 36,
                decoration: BoxDecoration(
                  // Reference ConversationComposer.tsx:2838-2852 @82a618d4:
                  // Stop is a `variant="secondary"` icon button, not the send
                  // circle recoloured, so it takes the theme's secondary
                  // surface and the foreground-coloured square (report row 36).
                  color: running
                      ? (style?.stopFill ?? colors.secondary)
                      : (enabled
                          ? (style?.sendActiveFill ?? style?.sendFill ?? colors.primary)
                          : (style?.sendFill ?? colors.primary)),
                  shape: BoxShape.circle,
                ),
                // Up arrow: direction-neutral, so no RTL mirroring needed.
                child: sending && !running
                    ? Center(
                        child: _SpokeSpinner(
                            color: style?.sendIconColor ??
                                colors.primaryForeground),
                      )
                    : running
                        // A filled square at half the control's diameter, the
                        // reference's `size-4` inside an `icon-md` button.
                        ? Center(
                            child: Container(
                              width: style?.stopIconSize ??
                                  (style?.sendDiameter ?? 36) * 0.5,
                              height: style?.stopIconSize ??
                                  (style?.sendDiameter ?? 36) * 0.5,
                              decoration: BoxDecoration(
                                  color: style?.stopIconColor ?? colors.foreground,
                                  borderRadius: BorderRadius.circular(2)),
                            ),
                          )
                        : Icon(
                  Icons.arrow_upward,
                  size: style?.sendIconSize ?? 20,
                  color: (enabled
                          ? (style?.sendActiveIconColor ?? style?.sendIconColor ?? colors.primaryForeground)
                          : (style?.sendIconColor ?? colors.primaryForeground)),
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
      onTap: onTap,
      excludeSemantics: true,

      child: ReevPressable(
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
                    s.leading != null
                        ? ExcludeSemantics(
                            child: SizedBox.square(
                              dimension: 16,
                              child: s.leading,
                            ),
                          )
                        : Icon(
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
                            ? reevLegibleText(
                                colors.foregroundSubtle,
                                colors.background,
                                colors.foreground,
                              )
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
                            color: reevLegibleText(
                              colors.foregroundSubtle,
                              colors.background,
                              colors.foreground,
                            ),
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

class _SuggFooter extends StatelessWidget {
  const _SuggFooter({required this.hints, required this.note});
  final List<ReevSuggestionHint> hints;
  final String? note;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final muted = reevLegibleText(
      colors.foregroundSubtle,
      colors.background,
      colors.foreground,
    );
    return Padding(
      padding: const EdgeInsetsDirectional.only(
        start: ReevSpacing.s3,
        end: ReevSpacing.s3,
        top: ReevSpacing.s2,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: ReevSpacing.s4,
            runSpacing: ReevSpacing.s1,
            children: [
              for (final h in hints)
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 22,
                      height: 22,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: colors.hover,
                        borderRadius: context.shape.smRadius,
                      ),
                      // Trigger glyphs are ASCII: pinned LTR inside RTL.
                      child: Directionality(
                        textDirection: TextDirection.ltr,
                        child: Text(
                          h.trigger,
                          style: type.sm.copyWith(color: muted),
                        ),
                      ),
                    ),
                    const SizedBox(width: ReevSpacing.s2),
                    Flexible(
                      child: Text(
                        h.label,
                        style: type.sm.copyWith(color: muted),
                      ),
                    ),
                  ],
                ),
            ],
          ),
          if (note != null)
            Padding(
              padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
              child: Row(
                children: [
                  Icon(Icons.info_outline, size: 14, color: muted),
                  const SizedBox(width: ReevSpacing.s2),
                  Flexible(
                    child: Text(note!, style: type.sm.copyWith(color: muted)),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

/// Eight-spoke spinner (old app send circle while the send is in flight).
class _SpokeSpinner extends StatefulWidget {
  const _SpokeSpinner({required this.color});
  final Color color;
  @override
  State<_SpokeSpinner> createState() => _SpokeSpinnerState();
}

class _SpokeSpinnerState extends State<_SpokeSpinner>
    with SingleTickerProviderStateMixin {
  late final AnimationController _c = AnimationController(
      vsync: this, duration: const Duration(milliseconds: 800))
    ..repeat();
  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SizedBox(
        width: 20,
        height: 20,
        child: AnimatedBuilder(
          animation: _c,
          builder: (_, _) => CustomPaint(
              painter: _SpokePainter(widget.color, (_c.value * 8).floor())),
        ),
      );
}

class _SpokePainter extends CustomPainter {
  _SpokePainter(this.color, this.head);
  final Color color;
  final int head;
  @override
  void paint(Canvas c, Size z) {
    final center = Offset(z.width / 2, z.height / 2);
    for (var i = 0; i < 8; i++) {
      final age = (head - i) % 8; // 0 = brightest
      final p = Paint()
        ..color = color.withValues(alpha: 1 - age * 0.11)
        ..strokeWidth = 2
        ..strokeCap = StrokeCap.round;
      final a = i * math.pi / 4;
      final d = Offset(math.sin(a), -math.cos(a));
      c.drawLine(center + d * 5, center + d * 9, p);
    }
  }

  @override
  bool shouldRepaint(_SpokePainter o) => o.head != head || o.color != color;
}
