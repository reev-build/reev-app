import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'min_hit_target.dart';
import '../interfaces/controller.dart';
import '../l10n/strings.dart';
import '../logic/mention_routing.dart';
import '../logic/mention_search.dart';
import '../logic/mention_types.dart';
import '../logic/prompt_triggers.dart';
import '../model/state.dart';
import 'package:reev_design/reev_design.dart';

import 'mention_panel.dart';
import 'min_hit_target.dart';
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
    this.onPickAttachments,
    this.onRetryAttachment,
    this.enterToSend = false,
    this.mentionSource,
    this.slashSource,
    this.onWhiteboardMentionSelected,
  });

  /// Per-category provider for the @ / # / $ panels. When null, [chipSource]
  /// gives the legacy files-only @ panel.
  final ComposerMentionSource? mentionSource;

  /// CLI catalog + skills + subagents behind the `/` panel. Null disables
  /// the slash trigger.
  final ComposerSlashSource? slashSource;

  /// Whiteboard picks are handed to the host (the board opens) instead of
  /// becoming a chip, matching the original onWhiteboardMentionSelected.
  final void Function(String boardId)? onWhiteboardMentionSelected;

  /// Attach button: returns the picked files as chips (host marks
  /// uploading/failed). Null makes the button inert.
  final Future<List<ComposerChip>> Function()? onPickAttachments;
  final void Function(String chipId)? onRetryAttachment;

  /// Hardware keyboards: Enter sends, Shift+Enter inserts a newline. Off by
  /// default so soft keyboards that emit Enter key events keep newline.
  final bool enterToSend;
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
  /// Paragraph direction of typed text: first strong char wins; null = ambient.
  TextDirection? _dir;
  final _ctl = TextEditingController();
  final _chips = <ComposerChip>[];
  bool _sending = false;
  bool get _busyChips => _chips.any((c) => c.uploading || c.failed);
  bool get _canSend =>
      widget.enabled &&
      !_busyChips &&
      (_ctl.text.trim().isNotEmpty || _chips.isNotEmpty);

  void addChip(ComposerChip c) {
    if (_chips.any((x) => x.id == c.id)) return;
    setState(() => _chips.add(c));
  }

  /// Host reports upload progress / failure for an attachment chip.
  void updateChip(ComposerChip c) {
    final i = _chips.indexWhere((x) => x.id == c.id);
    if (i < 0) return;
    setState(() => _chips[i] = c);
  }

  // ---- @ / # / $ mentions + / slash picker ------------------------------
  // Trigger rules ported from the original MentionPlugin.tsx /
  // SlashCommandPlugin.tsx; see logic/prompt_triggers.dart for the inferred
  // core (original lib/promptInputTriggers.ts was not in the source drop).
  int _seq = 0;
  ActivePromptInputTrigger? _active;
  String? _dismissedSig;
  int _selected = 0;

  /// Per-panel-group fetch state, keyed by group id.
  final Map<String, List<MentionItem>> _mentionItems = {};
  final Set<String> _mentionLoading = {};
  final Set<String> _mentionError = {};

  /// Display order: filtered per group, flattened commands -> skills ->
  /// subagents. Selection, keyboard nav and pick all index this list.
  List<SlashSuggestion> _slashFlat = const [];
  bool _slashLoading = false;
  bool _slashError = false;

  bool get _panelOpen => _active != null;

  void _onTextOrCaret() {
    final sel = _ctl.selection;
    ActivePromptInputTrigger? trig;
    if (sel.isValid && sel.isCollapsed) {
      final before =
          _ctl.text.substring(0, sel.baseOffset.clamp(0, _ctl.text.length));
      final t = extractActivePromptInputTrigger(before);
      if (t != null && _triggerEnabled(t.trigger)) trig = t;
    }
    // Esc dismisses by trigger+query signature; a different token clears the
    // dismissal, an identical one stays closed.
    final sig = getPromptInputTriggerSignature(trig);
    if (_dismissedSig != null && _dismissedSig != sig) _dismissedSig = null;
    if (_dismissedSig != null && _dismissedSig == sig) trig = null;
    if (trig == _active) return;
    setState(() {
      _active = trig;
      _selected = 0;
    });
    _seq++;
    _mentionItems.clear();
    _mentionLoading.clear();
    _mentionError.clear();
    _slashFlat = const [];
    _slashLoading = false;
    _slashError = false;
    if (trig == null) return;
    if (trig.trigger == '/') {
      _fetchSlash(trig.query);
    } else {
      _fetchMentionGroups(trig);
    }
  }

  bool _triggerEnabled(String trigger) => switch (trigger) {
        '@' ||
        '#' ||
        r'$' =>
          widget.mentionSource != null || widget.chipSource != null,
        '/' => widget.slashSource != null,
        _ => false,
      };

  List<MentionPanelGroupId> get _activeGroups =>
      getMentionPanelGroupOrder(_active?.trigger);

  MentionCategory _categoryOf(MentionPanelGroupId id) => switch (id) {
        MentionPanelGroupId.plugins => MentionCategory.plugins,
        MentionPanelGroupId.files => MentionCategory.files,
        MentionPanelGroupId.sessions => MentionCategory.sessions,
        MentionPanelGroupId.whiteboards => MentionCategory.whiteboards,
        MentionPanelGroupId.skills => MentionCategory.skills,
      };

  Future<void> _fetchMentionGroups(ActivePromptInputTrigger trig) async {
    final my = _seq;
    for (final groupId in _activeGroups) {
      final key = groupId.name;
      setState(() => _mentionLoading.add(key));
      try {
        final List<MentionItem> raw;
        final legacy = widget.chipSource;
        if (widget.mentionSource != null) {
          raw = await widget.mentionSource!.fetch(MentionRequest(
            category: _categoryOf(groupId),
            trigger: trig.trigger,
            query: trig.query,
            workspaceScope: getSessionMentionWorkspaceScope(trig.trigger),
          ));
        } else if (legacy != null && groupId == MentionPanelGroupId.files) {
          raw = [
            for (final c in await legacy.suggest(trig.query))
              MentionItem(
                  id: c.id,
                  category: MentionCategory.files,
                  label: c.label,
                  description: c.description ?? '',
                  value: c.value ?? c.label,
                  markdown: c.markdown ?? c.label)
          ];
        } else {
          raw = const [];
        }
        if (!mounted || my != _seq) return;
        // Files are ranked by the host search (like fileService); every
        // other category is filtered here with the shared fuzzy scorer,
        // exactly where the original providers apply it.
        final category = _categoryOf(groupId);
        final items = category == MentionCategory.files
            ? _capFiles(raw, trig.query)
            : filterMentionItemsWithOptions(raw, trig.query);
        setState(() {
          _mentionItems[key] = items;
          _mentionLoading.remove(key);
          _selected = coerceEnabledMentionIndex(_selected, _flatMentionItems());
        });
      } catch (_) {
        if (!mounted || my != _seq) return;
        setState(() {
          _mentionItems[key] = const [];
          _mentionLoading.remove(key);
          _mentionError.add(key);
        });
      }
    }
  }

  /// No query: 10-row preview (files-only default). With a query the host
  /// search already bounded the list.
  List<MentionItem> _capFiles(List<MentionItem> items, String query) {
    final limit = getMentionGroupLimitForQuery(
        query, mentionFilesOnlyDefaultPreviewLimit);
    if (limit == null || items.length <= limit) return items;
    return items.sublist(0, limit);
  }

  Future<void> _fetchSlash(String query) async {
    final my = _seq;
    setState(() {
      _slashLoading = true;
      _slashError = false;
    });
    try {
      final r = await widget.slashSource!.fetch(query);
      if (!mounted || my != _seq) return;
      setState(() {
        _slashFlat = _filterSlash(r, query);
        _slashLoading = false;
        // The panel keeps group order, but the default highlight lands on
        // the best fuzzy match across all groups.
        _selected = getBestPromptInputSuggestionIndex(
            [for (final s in _slashFlat) _asSuggestionItem(s)], query);
      });
    } catch (_) {
      if (!mounted || my != _seq) return;
      setState(() {
        _slashFlat = const [];
        _slashLoading = false;
        _slashError = true;
      });
    }
  }

  List<MentionItem> _flatMentionItems() => [
        for (final g in _activeGroups) ...?_mentionItems[g.name],
      ];

  PromptInputSuggestionItem _asSuggestionItem(SlashSuggestion s) =>
      PromptInputSuggestionItem(
          id: s.id,
          label: s.label,
          value: s.value,
          description: s.description,
          keywords: s.keywords);

  /// filterPromptInputSuggestions per group, flattened in panel order
  /// (commands, skills, subagents) like SlashCommandPlugin's
  /// filteredSuggestions.
  List<SlashSuggestion> _filterSlash(
      List<SlashSuggestion> items, String query) {
    final out = <SlashSuggestion>[];
    for (final group in SlashSuggestionGroup.values) {
      final groupItems = items.where((i) => i.group == group).toList();
      final filtered = filterPromptInputSuggestions(
          [for (final s in groupItems) _asSuggestionItem(s)], query);
      for (final f in filtered) {
        out.add(groupItems.firstWhere((s) => s.id == f.id));
      }
    }
    return out;
  }

  /// Removes the active trigger token from the text (plus a tail that
  /// continues the token past the caret) and returns the offset the caret
  /// lands on.
  int _removeActiveToken(List<String> candidates) {
    final trig = _active!;
    final text = _ctl.text;
    final caret = _ctl.selection.baseOffset.clamp(0, text.length);
    final start = caret - trig.query.length - 1;
    final tail = getActivePromptInputTokenTailLength(
        trig, text.substring(caret), candidates);
    _ctl.value = TextEditingValue(
        text: text.replaceRange(start, caret + tail, ''),
        selection: TextSelection.collapsed(offset: start));
    return start;
  }

  void _closePanel() {
    _seq++;
    setState(() {
      _active = null;
      _selected = 0;
      _mentionItems.clear();
      _mentionLoading.clear();
      _mentionError.clear();
      _slashFlat = const [];
      _slashLoading = false;
      _slashError = false;
    });
  }

  void _pickMention(int flatIndex) {
    final items = _flatMentionItems();
    if (flatIndex < 0 || flatIndex >= items.length) return;
    final item = items[flatIndex];
    if (item.disabled) return; // fail closed (V1 same-name plugin conflicts)
    if (item.category == MentionCategory.whiteboards &&
        widget.onWhiteboardMentionSelected != null) {
      _removeActiveToken([item.label, item.value, item.markdown]);
      _closePanel();
      widget.onWhiteboardMentionSelected!(item.value);
      return;
    }
    _removeActiveToken([item.label, item.value, item.markdown]);
    final chip = ComposerChip(item.id, item.label,
        kind: _chipKindOf(item),
        description: item.description,
        value: item.value,
        markdown: item.markdown);
    _closePanel();
    setState(() {
      if (!_chips.any((x) => x.id == chip.id)) _chips.add(chip);
    });
  }

  void _pickSlash(int flatIndex) {
    if (flatIndex < 0 || flatIndex >= _slashFlat.length) return;
    final s = _slashFlat[flatIndex];
    _removeActiveToken([s.label, s.value]);
    _closePanel();
    if (s.isAppCommand) {
      // App commands run on select: token removed, no insertion, no send.
      s.onRun!();
      return;
    }
    final chip = ComposerChip(s.id, s.label,
        kind: 'command',
        description: s.description,
        value: s.value,
        // INFERRED: buildSlashApplyMentionPayload.ts was not in the drop;
        // the command token itself is the canonical carrier.
        markdown: '/${s.value}');
    setState(() {
      if (!_chips.any((x) => x.id == chip.id)) _chips.add(chip);
    });
  }

  String _chipKindOf(MentionItem item) => switch (item.category) {
        MentionCategory.files =>
          item.data?.kind == 'directory' ? 'directory' : 'file',
        MentionCategory.skills => 'skill',
        MentionCategory.commands => 'command',
        MentionCategory.subagents => 'subagent',
        MentionCategory.whiteboards => 'whiteboard',
        MentionCategory.sessions => 'session',
        MentionCategory.plugins => 'plugin',
      };

  /// Hardware-keyboard handling while a panel is open: arrows navigate,
  /// Enter/Tab select, Esc dismisses by signature. Returns true when the
  /// key was consumed.
  bool _handlePanelKey(KeyEvent e) {
    if (!_panelOpen || e is! KeyDownEvent) return false;
    final k = e.logicalKey;
    final mention = _active!.trigger != '/';
    final count = mention ? _flatMentionItems().length : _slashFlat.length;
    if (k == LogicalKeyboardKey.escape) {
      _dismissedSig = getPromptInputTriggerSignature(_active);
      _closePanel();
      return true;
    }
    if (count == 0) return false;
    if (k == LogicalKeyboardKey.arrowDown) {
      setState(() => _selected = mention
          ? getNextEnabledMentionIndex(_selected, 1, _flatMentionItems())
          : (_selected + 1).clamp(0, count - 1));
      return true;
    }
    if (k == LogicalKeyboardKey.arrowUp) {
      setState(() => _selected = mention
          ? getNextEnabledMentionIndex(_selected, -1, _flatMentionItems())
          : (_selected - 1).clamp(0, count - 1));
      return true;
    }
    if (k == LogicalKeyboardKey.enter ||
        k == LogicalKeyboardKey.numpadEnter ||
        k == LogicalKeyboardKey.tab) {
      if (mention) {
        _pickMention(_selected);
      } else {
        _pickSlash(_selected);
      }
      return true;
    }
    return false;
  }

  Future<void> _attach() async {
    final pick = widget.onPickAttachments;
    if (pick == null) return;
    final r = await pick();
    if (!mounted) return;
    setState(() {
      for (final c in r) {
        if (!_chips.any((x) => x.id == c.id)) _chips.add(c);
      }
    });
  }

  final _fieldFocus = FocusNode();

  @override
  void initState() {
    super.initState();
    _ctl.addListener(_onTextOrCaret);
    // Panel keys are intercepted before the focus system dispatches them to
    // the editable (the original registers its handlers at
    // COMMAND_PRIORITY_CRITICAL).
    FocusManager.instance.addEarlyKeyEventHandler(_onEarlyKey);
  }

  KeyEventResult _onEarlyKey(KeyEvent e) {
    if (_handlePanelKey(e)) return KeyEventResult.handled;
    if (!_fieldFocus.hasFocus ||
        !widget.enterToSend ||
        e is! KeyDownEvent) {
      return KeyEventResult.ignored;
    }
    final k = e.logicalKey;
    if (k != LogicalKeyboardKey.enter &&
        k != LogicalKeyboardKey.numpadEnter) {
      return KeyEventResult.ignored;
    }
    if (HardwareKeyboard.instance.isShiftPressed) {
      return KeyEventResult.ignored;
    }
    if (_ctl.value.composing.isValid && !_ctl.value.composing.isCollapsed) {
      return KeyEventResult.ignored;
    }
    _send();
    return KeyEventResult.handled;
  }

  Future<void> _send() async {
    if (!_canSend) return;
    // Never touch composing text mid-IME: only send when composing is empty.
    if (_ctl.value.composing.isValid && !_ctl.value.composing.isCollapsed)
      return;
    if (_sending) return;
    final text = _ctl.text.trim();
    final chips = List<ComposerChip>.of(_chips);
    _ctl.clear();
    _closePanel();
    setState(() {
      _chips.clear();
      _sending = true;
    });
    try {
      await widget.onSend(text, chips);
    } catch (_) {
      // Optimistic clear, restore on failure (reev_composer flow.dart does
      // the same): a rejected send must not eat the user's message. Only
      // restore into an untouched field.
      if (mounted && _ctl.text.isEmpty && _chips.isEmpty) {
        _ctl.text = text;
        _ctl.selection = TextSelection.collapsed(offset: text.length);
        setState(() => _chips.addAll(chips));
      }
    } finally {
      if (mounted) setState(() => _sending = false);
    }
  }

  @override
  void dispose() {
    FocusManager.instance.removeEarlyKeyEventHandler(_onEarlyKey);
    _fieldFocus.dispose();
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
    final card = Padding(
      padding: EdgeInsets.fromLTRB(
          8, 4, 8, MediaQuery.paddingOf(context).bottom + 12),
      child: PaneCard(
        key: const Key('glass-composer'),
        shadow: false,
        flat: true,
        radius: 24,
        padding: const EdgeInsetsDirectional.fromSTEB(8, 7, 9, 9),
        child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (_chips.isNotEmpty)
                Semantics(
                  container: true,
                  label: s.t('attachStrip'),
                  child: SizedBox(
                    height: 48,
                    child: ListView(
                      key: const Key('chip-strip'),
                      scrollDirection: Axis.horizontal,
                      children: [
                        for (final c in _chips)
                          Padding(
                            padding: const EdgeInsetsDirectional.only(end: 6),
                            child: _ChipPill(
                              key: Key('chip-${c.id}'),
                              chip: c,
                              removeLabel: s.t('removeChip'),
                              uploadingLabel: s.t('uploading'),
                              failedLabel: s.t('uploadFailed'),
                              onRemove: () => setState(() => _chips.remove(c)),
                              onRetry: widget.onRetryAttachment == null
                                  ? null
                                  : () {
                                      widget.onRetryAttachment!(c.id);
                                    },
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 44),
                child: TextField(
                  key: const Key('composer-field'),
                  focusNode: _fieldFocus,
                  controller: _ctl,
                  enabled: widget.enabled,
                  minLines: 1,
                  maxLines: 8,
                  keyboardType: TextInputType.multiline,
                  textInputAction: TextInputAction.newline,
                  textDirection: _dir,
                  style: TextStyle(fontSize: 15, height: 20 / 15, color: fg),
                  onChanged: (_) => setState(() {
                    final tx = _ctl.text;
                    _dir = tx.isEmpty ? null : firstStrongDirection(tx);
                  }),
                  decoration: InputDecoration(
                    isCollapsed: true,
                    hintText: widget.enabled ? s.t('hint') : s.t('readOnly'),
                    hintStyle: TextStyle(
                        fontSize: 15,
                        height: 20 / 15,
                        color: colors.foregroundSubtlest),
                    filled: false,
                    border: InputBorder.none,
                    enabledBorder: InputBorder.none,
                    disabledBorder: InputBorder.none,
                    focusedBorder: InputBorder.none,
                    contentPadding:
                        const EdgeInsets.fromLTRB(0.5, 2.5, 0, 19.5),
                  ),
                ),
              ),
              const SizedBox(height: 6),
              Row(children: [
                const SizedBox(width: 8),
                SizedBox(
                  width: 44,
                  height: 44,
                  child: IconButton(
                    key: const Key('attach'),
                    tooltip: s.t('attach'),
                    padding: EdgeInsets.zero,
                    onPressed: widget.enabled ? _attach : null,
                    icon: PaneGlyphIcon(PaneGlyph.plus, size: 20, color: fg),
                  ),
                ),
                const SizedBox(width: 3),
                _lf(
                  compact,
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
                        constraints: const BoxConstraints(
                            minWidth: 44,
                            minHeight:
                                44), // row is already 44 tall (send button)
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 8),
                          child: Row(mainAxisSize: MainAxisSize.min, children: [
                            Semantics(
                                label: _modeLabel(s),
                                child: PaneGlyphIcon(PaneGlyph.hand,
                                    size: 17, color: fg)),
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
                                color: colors.foregroundSubtlest
                                    .withValues(alpha: 0.7)),
                          ),
                        ),
                      if (widget.modelLabel != null)
                        Flexible(
                          child: Padding(
                            padding: const EdgeInsetsDirectional.only(end: 12),
                            child:
                                Row(mainAxisSize: MainAxisSize.min, children: [
                              Flexible(
                                child: Text.rich(
                                  TextSpan(children: [
                                    TextSpan(
                                        text: widget.modelLabel!,
                                        style: TextStyle(color: fg)),
                                    TextSpan(
                                        text: ' ${s.t('on')}',
                                        style: TextStyle(
                                            color: colors.foregroundSubtlest)),
                                  ]),
                                  key: const Key('model-label'),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: TextStyle(
                                      fontSize: 13,
                                      color: colors.foregroundSubtle),
                                ),
                              ),
                              const SizedBox(width: 1),
                              Icon(Icons.expand_more,
                                  size: 16, color: colors.foregroundSubtle),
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
                  onTap: widget.running
                      ? widget.onStop
                      : (_canSend ? _send : null),
                ),
              ]),
            ]),
      ),
    );
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_panelOpen) _buildPanel(context, s),
        card,
      ],
    );
  }

  /// The suggestion panel above the composer card: grouped mention panel
  /// for @ / # / $ (group order from mentionPanelRouting.ts) or the slash
  /// picker for `/` (commands, then skills, then subagents).
  Widget _buildPanel(BuildContext context, PaneStrings s) {
    final trig = _active!;
    if (trig.trigger == '/') {
      final hasQuery = hasMentionQuery(trig.query);
      return PromptSuggestionPanel(
        key: const Key('mention-panel'),
        title: s.t('slashPanel'),
        trigger: '/',
        selectedIndex: _selected,
        hasActiveQuery: hasQuery,
        onSelect: _pickSlash,
        description: hasQuery ? '' : s.t('slashSearchHint'),
        sections: _slashSections(s),
      );
    }
    final hasQuery = hasMentionQuery(trig.query);
    return PromptSuggestionPanel(
      key: const Key('mention-panel'),
      title: s.t('mentionPanel'),
      trigger: trig.trigger,
      selectedIndex: _selected,
      hasActiveQuery: hasQuery,
      onSelect: _pickMention,
      description: hasQuery
          ? ''
          : switch (trig.trigger) {
              '#' => s.t('mentionSessionsSearchHint'),
              r'$' => s.t('mentionSkillsSearchHint'),
              _ => s.t('mentionSearchHint'),
            },
      emptyText: hasQuery ? s.t('mentionEmptyResults') : '',
      // buildVisibleMentionGroups: only groups that are loading, errored,
      // or holding items reach the panel.
      sections: [
        for (final g in _activeGroups)
          if (_mentionLoading.contains(g.name) ||
              _mentionError.contains(g.name) ||
              (_mentionItems[g.name] ?? const []).isNotEmpty)
            _mentionSection(s, g),
      ],
    );
  }

  PromptSuggestionSection _mentionSection(
      PaneStrings s, MentionPanelGroupId groupId) {
    final key = groupId.name;
    final items = _mentionItems[key] ?? const <MentionItem>[];
    final title = switch (groupId) {
      MentionPanelGroupId.plugins => s.t('mentionPluginsTitle'),
      MentionPanelGroupId.files => s.t('mentionFilesTitle'),
      MentionPanelGroupId.sessions => s.t('mentionSessionsTitle'),
      MentionPanelGroupId.whiteboards => s.t('mentionWhiteboardsTitle'),
      MentionPanelGroupId.skills => s.t('mentionSkillsTitle'),
    };
    return PromptSuggestionSection(
      id: key,
      title: title,
      // `#` session groups show their header even as the only section.
      showHeader: _active?.trigger == '#',
      loading: _mentionLoading.contains(key),
      errorText: _mentionError.contains(key) ? s.t('mentionError') : null,
      loadingText: s.t('mentionLoading'),
      emptyText: switch (groupId) {
        MentionPanelGroupId.plugins => s.t('mentionPluginsEmpty'),
        MentionPanelGroupId.files => s.t('mentionFilesEmpty'),
        MentionPanelGroupId.sessions => s.t('mentionSessionsEmpty'),
        MentionPanelGroupId.whiteboards => s.t('mentionWhiteboardsEmpty'),
        MentionPanelGroupId.skills => s.t('mentionSkillsEmpty'),
      },
      options: [
        for (final item in items)
          PromptSuggestionOption(
            id: item.id,
            label: item.displayLabel ?? item.label,
            description: item.description,
            disabled: item.disabled,
            disabledReason: item.disabledReason,
            icon: _mentionIcon(item),
          ),
      ],
    );
  }

  List<PromptSuggestionSection> _slashSections(PaneStrings s) {
    PromptSuggestionSection section(SlashSuggestionGroup group, String id,
            String title, String emptyText) =>
        PromptSuggestionSection(
          id: id,
          title: title,
          emptyText: emptyText,
          loadingText: s.t('mentionLoading'),
          options: [
            for (final item in _slashFlat.where((i) => i.group == group))
              PromptSuggestionOption(
                  id: item.id,
                  label: item.label,
                  description: item.description,
                  icon: switch (group) {
                    SlashSuggestionGroup.commands => Icons.terminal,
                    SlashSuggestionGroup.skills => Icons.auto_awesome,
                    SlashSuggestionGroup.subagents => Icons.smart_toy_outlined,
                  }),
          ],
        );
    final groups = [
      section(SlashSuggestionGroup.commands, 'commands',
          s.t('slashCommandsTitle'), s.t('slashCommandsEmpty')),
      section(SlashSuggestionGroup.skills, 'skills', s.t('mentionSkillsTitle'),
          s.t('mentionSkillsEmpty')),
      section(SlashSuggestionGroup.subagents, 'subagents',
          s.t('slashSubagentsTitle'), s.t('slashSubagentsEmpty')),
    ];
    // Empty groups with no query stay visible like the original sections;
    // with an active query only groups with results show.
    if (_slashLoading) {
      return [
        PromptSuggestionSection(
            id: 'loading',
            title: '',
            loading: true,
            loadingText: s.t('mentionLoading'))
      ];
    }
    if (_slashError) {
      return [
        PromptSuggestionSection(
            id: 'error', title: '', errorText: s.t('mentionError'))
      ];
    }
    return groups
        .where((g) =>
            g.options.isNotEmpty || !hasMentionQuery(_active?.query ?? ''))
        .toList();
  }

  IconData _mentionIcon(MentionItem item) => switch (item.category) {
        MentionCategory.files => item.data?.kind == 'directory'
            ? Icons.folder_outlined
            : Icons.insert_drive_file_outlined,
        MentionCategory.skills => Icons.auto_awesome,
        MentionCategory.commands => Icons.terminal,
        MentionCategory.subagents => Icons.smart_toy_outlined,
        MentionCategory.whiteboards => Icons.palette_outlined,
        MentionCategory.sessions => Icons.chat_bubble_outline,
        MentionCategory.plugins => Icons.extension_outlined,
      };
}

/// 42px circle with a soft glow inside a 44px touch target. Fill = primary,
/// 50% opacity when disabled.
class _SendButton extends StatelessWidget {
  const _SendButton(
      {super.key, required this.tooltip, required this.icon, this.onTap});
  final String tooltip;
  final IconData icon;
  final VoidCallback? onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Semantics(
        button: true,
        enabled: onTap != null,
        label: tooltip,
        excludeSemantics: true,
        onTap: onTap,
        child: Tooltip(
          message: tooltip,
          excludeFromSemantics: true,
          child: InkResponse(
            onTap: onTap,
            radius: 22,
            child: Opacity(
              opacity: onTap == null ? 0.5 : 1,
              child: SizedBox(
                width: 44,
                height: 44,
                child: Center(
                  child: Stack(
                      clipBehavior: Clip.none,
                      alignment: Alignment.center,
                      children: [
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
                                colors: [
                                  c.primary.withValues(alpha: 0.2),
                                  c.primary.withValues(alpha: 0)
                                ],
                                stops: const [0.74, 1],
                              ),
                            ),
                          ),
                        ),
                        Container(
                          width: 42,
                          height: 42,
                          decoration: BoxDecoration(
                              color: c.primary, shape: BoxShape.circle),
                          child:
                              Icon(icon, size: 20, color: c.primaryForeground),
                        ),
                      ]),
                ),
              ),
            ),
          ),
        ));
  }
}

Widget _lf(bool compact, {required Widget child}) =>
    compact ? child : Flexible(flex: 4, child: child);

IconData _chipIcon(String kind) => switch (kind) {
      'image' => Icons.image_outlined,
      'directory' => Icons.folder_outlined,
      'skill' => Icons.auto_awesome,
      'command' => Icons.terminal,
      'session' => Icons.chat_bubble_outline,
      'subagent' => Icons.smart_toy_outlined,
      'plugin' => Icons.extension_outlined,
      'whiteboard' => Icons.palette_outlined,
      'attachment' => Icons.attach_file,
      _ => Icons.insert_drive_file_outlined,
    };

/// Attachment / mention pill: leading kind icon (spinner while uploading,
/// error icon when failed), label wraps up to two lines capped at 200 wide,
/// 44px remove target.
class _ChipPill extends StatelessWidget {
  const _ChipPill({
    super.key,
    required this.chip,
    required this.removeLabel,
    required this.uploadingLabel,
    required this.failedLabel,
    required this.onRemove,
    this.onRetry,
  });
  final ComposerChip chip;
  final String removeLabel;
  final String uploadingLabel;
  final String failedLabel;
  final VoidCallback onRemove;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final failed = chip.failed;
    final fg = failed ? c.destructive : c.foreground;
    final status =
        failed ? failedLabel : (chip.uploading ? uploadingLabel : null);
    return Semantics(
      container: true,
      label: status == null ? chip.label : '${chip.label}, $status',
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: failed ? c.destructive.withValues(alpha: 0.08) : c.selected,
          border: Border.all(color: failed ? c.destructive : c.border),
          borderRadius: BorderRadius.circular(12),
        ),
        child: Row(mainAxisSize: MainAxisSize.min, children: [
          InkWell(
            key: Key('chip-main-${chip.id}'),
            borderRadius: BorderRadius.circular(12),
            onTap: failed ? onRetry : null,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44, maxWidth: 200),
              child: Padding(
                padding: const EdgeInsetsDirectional.only(start: 10, end: 2),
                child: Row(mainAxisSize: MainAxisSize.min, children: [
                  if (chip.uploading)
                    SizedBox(
                        width: 14,
                        height: 14,
                        child: CircularProgressIndicator(
                            strokeWidth: 1.5, color: c.foregroundSubtle))
                  else
                    Icon(failed ? Icons.error_outline : _chipIcon(chip.kind),
                        size: 16, color: fg),
                  const SizedBox(width: 6),
                  Flexible(
                    child: Text(chip.label,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(fontSize: 13, color: fg)),
                  ),
                ]),
              ),
            ),
          ),
          SizedBox(
            width: 44,
            height: 44,
            child: IconButton(
              key: Key('chip-remove-${chip.id}'),
              tooltip: removeLabel,
              padding: EdgeInsets.zero,
              onPressed: onRemove,
              icon: Icon(Icons.close, size: 16, color: c.foregroundSubtle),
            ),
          ),
        ]),
      ),
    );
  }
}
