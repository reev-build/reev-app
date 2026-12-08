import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import '../l10n/strings.dart';
import '../model/state.dart';

/// Permission prompt docked in the composer slot. Renders the design-system
/// ReevApprovalDock for every prompt: one numbered full-width row per wire
/// option in wire order (Allow / Always allow / Deny), like the reference
/// PermissionDialog, plus a free-text slot when the wire offers one.
/// Mapping: first non-deny option = Allow, second = Always, destructive =
/// Deny, free-text option = the text slot, anything else = extra option.
/// The wire says rejection by kind, not by a destructive flag: `rejectOnce` /
/// `rejectAlways` are the Deny options.
bool _isReject(PermissionOption e) =>
    e.destructive ||
    (e.kind != null && (e.kind!.startsWith('reject') || e.kind == 'deny'));

class PermissionDock extends StatefulWidget {
  const PermissionDock(
      {super.key, required this.prompt, required this.onAnswer});
  final PermissionPrompt prompt;
  final Future<void> Function(String optionId, String? text) onAnswer;
  @override
  State<PermissionDock> createState() => _PermissionDockState();
}

class _PermissionDockState extends State<PermissionDock> {
  /// The row the user picked but has not answered yet. The reference answers
  /// on a second tap of that row or on Confirm, never on the first tap
  /// (PermissionDialog.tsx:1047-1051, :1272-1285): a permission grant is a
  /// decision, and one tap away from any row it can be a mis-tap.
  String? _picked;

  /// What the user has typed into the note. Kept here, not only in the field,
  /// because a note is not always an answer of its own: the reference types the
  /// reason into the picked deny row and submits the two together
  /// (PermissionDialog.tsx:1215-1252), and Confirm has to carry it.
  String _note = '';

  /// Focus targets: one per numbered row, keyed by option id, plus the note
  /// field. A permission that appears moves focus onto its first option, so a
  /// screen reader announces the choice instead of leaving focus on whatever
  /// was behind it (PermissionDialog.tsx:637-660 does the same in the web
  /// dialog). The rows paint no focus highlight of their own, because a ring
  /// around a full-width row on a phone reads as a stray box.
  final Map<String, FocusNode> _rowFocus = <String, FocusNode>{};
  final FocusNode _noteFocus = FocusNode(debugLabel: 'permission-note');

  FocusNode _rowNodeFor(String id) => _rowFocus.putIfAbsent(
      id, () => FocusNode(debugLabel: 'permission-option-$id'));

  @override
  void initState() {
    super.initState();
    _focusFirstOption();
  }

  @override
  void dispose() {
    for (final n in _rowFocus.values) {
      n.dispose();
    }
    _noteFocus.dispose();
    super.dispose();
  }

  @override
  void didUpdateWidget(PermissionDock old) {
    super.didUpdateWidget(old);
    // A different prompt is a different question; the pick does not carry.
    if (old.prompt.id != widget.prompt.id) {
      _picked = null;
      _note = '';
      _focusFirstOption();
    }
  }

  /// Focus the first row the user can answer, once the dock is laid out - but
  /// never away from a field that already holds the keyboard. A permission can
  /// arrive while someone is mid-message in the composer, and pulling focus
  /// out of that field would swallow what they were writing.
  void _focusFirstOption() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || _noteOwnsKeyboard()) return;
      final first =
          widget.prompt.options.where((e) => !e.freeText && e.enabled).firstOrNull;
      if (first == null) return;
      _rowNodeFor(first.id).requestFocus();
    });
  }

  /// True when the note field owns the keyboard: a digit typed there is text,
  /// never an answer. The reference keeps the textarea's own key handler and
  /// stops propagation (PermissionDialog.tsx:735-744), so the shortcut scope
  /// here is the option rows only.
  bool _noteOwnsKeyboard() {
    final f = FocusManager.instance.primaryFocus;
    if (f == null) return false;
    // The text field's focus node sits inside its EditableText: the widget at
    // the node is a Focus with debugLabel "EditableText", so check the label
    // and the ancestor, not the widget type.
    if (f.debugLabel == 'EditableText') return true;
    return f.context?.findAncestorWidgetOfExactType<EditableText>() != null;
  }

  static int? _digitOf(LogicalKeyboardKey k) {
    const digits = [
      LogicalKeyboardKey.digit1,
      LogicalKeyboardKey.digit2,
      LogicalKeyboardKey.digit3,
      LogicalKeyboardKey.digit4,
      LogicalKeyboardKey.digit5,
      LogicalKeyboardKey.digit6,
      LogicalKeyboardKey.digit7,
      LogicalKeyboardKey.digit8,
      LogicalKeyboardKey.digit9,
      LogicalKeyboardKey.numpad1,
      LogicalKeyboardKey.numpad2,
      LogicalKeyboardKey.numpad3,
      LogicalKeyboardKey.numpad4,
      LogicalKeyboardKey.numpad5,
      LogicalKeyboardKey.numpad6,
      LogicalKeyboardKey.numpad7,
      LogicalKeyboardKey.numpad8,
      LogicalKeyboardKey.numpad9,
    ];
    final i = digits.indexOf(k);
    if (i < 0) return null;
    return (i % 9) + 1;
  }

  void _move(int delta, List<PermissionOption> rows) {
    if (rows.isEmpty) return;
    final cur = rows.indexWhere((e) => e.id == _picked);
    var i = cur < 0 ? (delta > 0 ? 0 : rows.length - 1) : cur + delta;
    for (var n = 0; n < rows.length; n++) {
      i = (i + rows.length) % rows.length;
      if (rows[i].enabled) break;
    }
    setState(() => _picked = rows[i].id);
  }

  /// The reference's option shortcuts (PermissionDialog.tsx:765-810): a digit
  /// answers that row, arrows move the selection, Enter confirms it.
  KeyEventResult _onKey(KeyEvent ev, List<PermissionOption> rows) {
    if (ev is KeyUpEvent) return KeyEventResult.ignored;
    if (_noteOwnsKeyboard()) return KeyEventResult.ignored;
    final k = ev.logicalKey;
    final d = _digitOf(k);
    if (d != null) {
      if (d <= rows.length && rows[d - 1].enabled) {
        ReevHaptics.fire(ReevHapticKind.medium);
        widget.onAnswer(rows[d - 1].id, null);
      }
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.arrowDown ||
        k == LogicalKeyboardKey.arrowRight) {
      _move(1, rows);
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.arrowUp || k == LogicalKeyboardKey.arrowLeft) {
      _move(-1, rows);
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.enter || k == LogicalKeyboardKey.numpadEnter) {
      final p = _picked;
      if (p != null) {
        ReevHaptics.fire(ReevHapticKind.medium);
        widget.onAnswer(p, null);
      }
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  void _pick(PermissionOption e) {
    if (!e.enabled) return;
    if (_picked == e.id) {
      widget.onAnswer(e.id, null);
      return;
    }
    setState(() => _picked = e.id);
    _focusPicked(e);
  }

  /// The note as a rejection's reason, or null when it is not one: only a
  /// reject carries a reason, and only when something was typed.
  String? _reasonFor(String optionId) {
    final e = widget.prompt.options
        .where((o) => !o.freeText && o.id == optionId)
        .firstOrNull;
    if (e == null || !_isReject(e)) return null;
    final typed = _note.trim();
    return typed.isEmpty ? null : typed;
  }

  /// The picked row takes focus, so a screen reader lands on the choice.
  ///
  /// The note is deliberately not focused from here. The reference focuses its
  /// textarea when the deny-with-a-reason row is selected, and in a browser
  /// that is free: a caret appears and nothing else happens. On a phone the
  /// same line raises the keyboard, which is far heavier than the move the
  /// reference intended, and Deny is the answer people give fastest. So the
  /// row keeps the focus and the note opens on an explicit tap, which is where
  /// its focus comes from.
  void _focusPicked(PermissionOption e) {
    _rowNodeFor(e.id).requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final prompt = widget.prompt;
    final onAnswer = widget.onAnswer;
    final s = PaneStrings.of(context);
    final o = prompt.options;
    // A pick that the current prompt no longer offers answers nothing.
    final picked =
        o.any((e) => !e.freeText && e.id == _picked) ? _picked : null;
    // Reference: a prompt raised by a subagent names that subagent, so it is
    // not mistaken for one raised by the session in view
    // (InteractionRequestOriginBadge.tsx:10-20).
    final origin = prompt.origin;
    final originLabel = origin == null || !origin.isSubagent
        ? null
        : (origin.description != null && origin.description!.isNotEmpty)
            ? s.tf('originSubagentNamed', {'description': origin.description!})
            : s.t('originSubagent');
    // The rows the number keys address, in wire order.
    final numberedOnly = [
      for (final e in o)
        if (!e.freeText) e
    ];
    final deny = o.where(_isReject).firstOrNull;
    final free = o.where((e) => e.freeText).firstOrNull;
    // Reference (PermissionDialog): one numbered row per option, in wire
    // order - Allow, Always allow, Deny - with the free-text slot below. The
    // engine's own labels are used verbatim; only the kind decides styling,
    // so a rejection is never rendered as an extra grant and there is no
    // phantom "Cancel" in the deny slot.
    final numbered = <ReevApprovalOption>[
      for (final e in o)
        if (!e.freeText)
          ReevApprovalOption(
            label: e.label,
            description: e.description,
            reject: _isReject(e),
            selected: picked == e.id,
            tag: e.elevated ? s.t('notRecommended') : null,
            kind: e.elevated
                ? ReevApprovalOptionKind.elevated
                : ReevApprovalOptionKind.normal,
            onTap: e.enabled ? () => _pick(e) : null,
            focusNode: _rowNodeFor(e.id),
          ),
    ];
    final risk = switch (prompt.risk) {
      PermissionRisk.low => ReevApprovalRisk.low,
      PermissionRisk.medium => ReevApprovalRisk.medium,
      PermissionRisk.high => ReevApprovalRisk.high,
    };
    final riskLabel = s.t(switch (prompt.risk) {
      PermissionRisk.low => 'riskLow',
      PermissionRisk.medium => 'riskMedium',
      PermissionRisk.high => 'riskHigh',
    });
    return Padding(
      key: const Key('permission-dock'),
      padding: EdgeInsets.fromLTRB(
          10, 4, 10, MediaQuery.paddingOf(context).bottom + 12),
      child: ConstrainedBox(
        constraints:
            BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.62),
        // The reference keeps the option rows and Confirm pinned and scrolls
        // only the content above them (PermissionDialog.tsx:898 max-h with
        // overflow-hidden, options pinned at :965). Wrapping the whole dock in
        // one scroll view put Allow and Deny below the fold on a long command,
        // so the dock pins them and scrolls the block above them instead.
        child: Builder(builder: (ctx) {
          // Pinning only holds when the option rows plus Confirm fit under the
          // cap. The reference switches to a single scroll container on a short
          // viewport ([@media(min-height:36rem)]); a large text scale is the
          // same case, and pinning there overflows instead of scrolling.
          final scale = MediaQuery.textScalerOf(ctx).scale(1);
          final pin = scale <= 1.5;
          final column = Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (prompt.header != null)
                Padding(
                    key: const Key('permission-dock-header'),
                    padding: const EdgeInsets.only(bottom: 8),
                    child: prompt.header),
              _PinSlot(
                pin: pin,
                // The shortcut scope is the dock itself, never the pane, and
                // _onKey ignores keys while the note field has focus.
                child: Focus(
                  autofocus: true,
                  onKeyEvent: (n, ev) => _onKey(ev, numberedOnly),
                  child: ReevApprovalDock(
                    pinActions: pin,
                    keyboardHint: s.t('permHint'),
                    originLabel: originLabel,
                    title: prompt.subject,
                    riskLabel: riskLabel,
                    risk: risk,
                    // Reference: the card's subtitle is the awaiting line; each
                    // option carries its own description in its row.
                    description: s.t('awaiting'),
                    command: prompt.command,
                    // Backend may send the engine detail or raw tool input here
                    // (v4_bridge): collapse any newlines so the chip stays one
                    // line; the kit chip ellipsizes overflow.
                    meta: [
                      if (prompt.detail != null)
                        ReevApprovalMeta(
                            prompt.detail!
                                .trim()
                                .replaceAll(RegExp(r'\s*\n+\s*'), ' '),
                            icon: Icons.folder_outlined)
                    ],
                    // Unused while numberedOptions is set; kept for the ctor.
                    allowLabel: s.t('confirm'),
                    denyLabel: deny?.label ?? s.t('cancel'),
                    numberedOptions: numbered,
                    // The reference's Confirm (common.confirm): answers the picked
                    // row. Disabled-looking until something is picked, because it has
                    // nothing to confirm yet.
                    confirmLabel: s.t('confirm'),
                    onConfirm: picked == null
                        ? null
                        : () => onAnswer(picked, _reasonFor(picked)),
                    freeTextHint: free == null ? null : s.t('permFree'),
                    freeTextSendLabel: free == null ? null : s.t('send'),
                    onFreeText: free == null
                        ? null
                        : (text) {
                            final typed = text.trim();
                            // A note typed while a rejection is picked is that
                            // rejection's reason: it answers the deny row, the
                            // way the reference submits it. With nothing picked
                            // the note is the answer itself, on the free-text
                            // option the wire offered for it.
                            final reject = o
                                .where((e) => !e.freeText && e.id == _picked)
                                .where(_isReject)
                                .firstOrNull;
                            _note = '';
                            onAnswer(reject?.id ?? free.id, typed);
                          },
                    noteFocusNode: free == null ? null : _noteFocus,
                    onNoteChanged: (v) => _note = v,
                  ),
                ),
              ),
            ],
          );
          return pin ? column : SingleChildScrollView(child: column);
        }),
      ),
    );
  }
}

/// Wraps the dock in a Flexible only when the pinned layout is in use; a
/// Flexible inside an unbounded scroll view would throw.
class _PinSlot extends StatelessWidget {
  const _PinSlot({required this.pin, required this.child});
  final bool pin;
  final Widget child;
  @override
  Widget build(BuildContext context) => pin ? Flexible(child: child) : child;
}
