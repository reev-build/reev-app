import 'package:material_ui/material_ui.dart';

import 'dart:convert';

import 'dart:async';

import 'package:flutter/services.dart';

import 'builders.dart';
import 'subagent_colors.dart';
import 'automation_cards.dart';
import 'cua.dart';
import 'offpeak_card.dart';
import 'workflow_runs.dart';
import 'cua_image_cache.dart';

import 'package:reev_design/reev_design.dart';
import 'package:reev_code/reev_code.dart'
    show CodeTokenKind, KeywordHighlighter, codeSpanStyle;
import 'package:reev_diff_viewer/reev_diff_viewer.dart'
    show ReevDiffLabels, ReevLightweightDiffPreview;
import 'package:reev_file_icons/reev_file_icons.dart';

import 'grouper.dart';
import 'model.dart';
import 'registry.dart';
import 'spec.dart';
import 'theme.dart';
import 'identity.dart';
import 'turn_group.dart';

/// Bounded LRU of expanded state keyed by toolCallId (no global ever-growing map).
/// Open/collapsed state per tool call, kept across rebuilds.
///
/// Keyed by toolCallId, so two rows that share an id share one entry and one
/// ValueKey: the second overwrites the first, and the symptom is a card
/// closing itself for no visible reason. The ids have to stay unique.
///
/// The capacity is a window, not a preference: a long turn has to keep its
/// open cards, and a card older than the window silently returns to its
/// autoOpen default (test/open_state_store_test.dart pins the number).
class OpenStateStore {
  final int capacity;
  final _m = <String, bool>{};
  OpenStateStore({this.capacity = 200});
  bool? get(String id) {
    final v = _m.remove(id);
    if (v != null) _m[id] = v;
    return v;
  }

  void set(String id, bool open) {
    _m.remove(id);
    _m[id] = open;
    while (_m.length > capacity) {
      _m.remove(_m.keys.first);
    }
  }

  int get length => _m.length;
}

/// The card's own store, handed to its body so the body's toggles ("show
/// more", "View call details") survive the lazy list disposing the row. Keys
/// are `<toolCallId>#<name>`, in the same bounded LRU as the open flag.
class _BodyMemo extends InheritedWidget {
  const _BodyMemo({required this.store, required this.id, required super.child});
  final OpenStateStore? store;
  final String id;

  static _BodyMemo? maybeOf(BuildContext c) =>
      c.getInheritedWidgetOfExactType<_BodyMemo>();

  bool? read(String name) => store?.get('$id#$name');
  void write(String name, bool v) => store?.set('$id#$name', v);

  @override
  bool updateShouldNotify(_BodyMemo o) => false;
}

const int kPreviewChars = 4000;

/// The elapsed time on a running row. "Running" is the same word for a call
/// that is working and one whose result will never arrive, and the duration is
/// the only thing on the row that can tell them apart.
class _Elapsed extends StatefulWidget {
  const _Elapsed({required this.since, required this.color, required this.l});
  final int since;
  final Color color;
  final ToolStrings l;
  @override
  State<_Elapsed> createState() => _ElapsedState();
}

class _ElapsedState extends State<_Elapsed> {
  Timer? _t;

  @override
  void initState() {
    super.initState();
    _t = Timer.periodic(const Duration(seconds: 1), (_) {
      if (mounted) setState(() {});
    });
  }

  @override
  void dispose() {
    _t?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final ms = DateTime.now().millisecondsSinceEpoch - widget.since;
    final secs = ms < 0 ? 0 : ms ~/ 1000;
    // The unit is a word, so it comes from the catalog: an Arabic row reads
    // "١٢ ث" rather than carrying Latin letters into a right-to-left line.
    final label = secs < 60
        ? widget.l.t('elapsedSeconds', {'s': '$secs'})
        : widget.l.t('elapsedMinutes', {'m': '${secs ~/ 60}', 's': '${secs % 60}'});
    return Text(label, style: TextStyle(color: widget.color, fontSize: 12));
  }
}

class ToolCard extends StatefulWidget {
  final ToolCardSpec spec;
  final String id;
  final OpenStateStore? store;
  final void Function(String)? onSummaryAction;

  /// Opens a file the row names, in the host's workspace pane. Null when the
  /// host offers no pane (a read-only child tab, or a surface with no shell).
  final void Function(String path)? onOpenFile;

  /// Body for BodyKind.children (Explore/Execute/Changes groups).
  final Widget? childrenBody;

  /// Children inside Explore groups render without a leading icon (original showIcon=false).
  final bool showIcon;

  /// Icon + tool name only (user ruling 8:14 PM). Details live in the expanded body.
  final bool nameOnly;

  /// o125 server sub-label; replaces the builder's summary text when set.
  final String? subLabel;

  /// Row min height. 28 = one tight line; the whole row is the tap target.
  /// The reference sets no height at all and adds no vertical padding to a tool
  /// row (ToolSummaryRow.tsx:182 @82a618d4,209,229 is a single inline flex line; the
  /// spacing between rows lives only in the group container,
  /// ConversationTurnGroup.tsx:458 @82a618d4). 28 is the package's existing tight-list
  /// value: one 14px line with 7px above and below, which keeps the row a
  /// comfortable target without the 44 that made two lines look like a gap.
  final double rowHeight;

  /// The strings this card's own labels come from. Required, not defaulted:
  /// a card that cannot know the language must not guess one, or it renders
  /// English inside an Arabic app and no test that asserts the strings it was
  /// handed can see it. That is exactly how the automation tail shipped
  /// English in Arabic.
  final ToolStrings l10n;
  const ToolCard({
    super.key,
    required this.spec,
    required this.id,
    this.store,
    this.onSummaryAction,
    this.onOpenFile,
    this.childrenBody,
    this.showIcon = true,
    this.nameOnly = false,
    this.subLabel,
    this.rowHeight = 28,
    required this.l10n,
  });
  @override
  State<ToolCard> createState() => _ToolCardState();
}

class _ToolCardState extends State<ToolCard> {
  late bool _open;

  /// A failed card opens by itself so the reason is on screen without a tap.
  /// Deliberate departure (user ruling, 2026-12-06) from the reference, where
  /// the failure sat behind the "Failed" word (ToolLayout.tsx:241-290 @82a618d4).
  /// What the user toggled is in the store and wins.
  ///
  /// A finished card starts closed, which is the reference's rule rather than
  /// ours: ToolLayout.tsx:108-111 initialises isOpen from the persisted map or
  /// false, :113 makes isExpanded forceOpen || (canToggle && isOpen), and :319
  /// draws the summary row either way - so a closed card still shows the kind
  /// label, the primary and secondary text and the status. Its autoOpen path
  /// (:155-170) is one-shot and no renderer sets it; `autoOpen` here is that
  /// same switch, kept for a renderer that wants it.
  ///
  /// This used to open every card that had a body, on the owner's complaint
  /// that he could not see inside a tool row without knowing to press it. The
  /// summary row answers that without the departure: the row a closed card
  /// draws carries the kind label and the command, and the body is one tap
  /// away.
  static bool _openByDefault(ToolCardSpec s) =>
      s.autoOpen || s.status == CardStatus.failed;

  @override
  void initState() {
    super.initState();
    _open = widget.store?.get(widget.id) ?? _openByDefault(widget.spec);
  }

  @override
  void didUpdateWidget(ToolCard old) {
    super.didUpdateWidget(old);
    // A different call in the same slot is a different card: never inherit
    // the previous one's open state (the timeline keys by row id, so this is
    // the safety net for any host that does not).
    if (old.id != widget.id) {
      _open = widget.store?.get(widget.id) ?? _openByDefault(widget.spec);
    }
    final s = widget.spec;
    // A call that fails while the card is on screen opens on the same rule.
    if (old.spec.status != s.status &&
        s.status == CardStatus.failed &&
        widget.store?.get(widget.id) == null) {
      _open = true;
    }
    // A body that lands after the row was built does not open the card: the
    // default is closed and the summary row already shows what ran, so opening
    // here would put back the departure the default above removes - and for a
    // live row it would fire on every call, since the output arrives after the
    // row. A reader who opened it keeps it open (the store holds their choice),
    // and a failure still opens by the rule above.
    if (old.spec.status != s.status &&
        s.autoCollapseOnComplete &&
        (s.status == CardStatus.done) &&
        widget.store?.get(widget.id) == null) {
      _open = false;
    }
  }

  void _toggle() {
    setState(() => _open = !_open);
    widget.store?.set(widget.id, _open);
  }

  Color _statusColor(ToolCardColors c) => switch (widget.spec.status) {
        CardStatus.pending => c.warning,
        CardStatus.running => c.progress,
        CardStatus.done => c.success,
        CardStatus.failed => c.destructive,
        CardStatus.stopped => c.subtle,
      };

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final s = widget.spec;
    final ltr = s.forceLtr;
    // Name and data share one line now, so a status word that is the same
    // string as the kind label would print it twice ("Running Running"). The
    // running state is already the shimmer; the word only earns its place when
    // it says something the kind label does not (the reference's badge,
    // ToolSummaryRow.tsx:92-93 @82a618d4).
    final showWord = s.statusLabel.isNotEmpty &&
        (s.showStatusLabel || s.showFailureStatus) &&
        s.statusLabel != s.kindLabel;
    Widget word({bool ellipsize = false}) => _FailureStatusWord(
          ellipsize: ellipsize,
              label: s.statusLabel,
              error: s.errorText,
              copyLabel: s.copyErrorLabel,
              copiedLabel: s.copyErrorCopiedLabel,
              // The word's colour comes from the row's own status, so a card
              // that reports someone else's failure (a child task that failed
              // while the call itself succeeded) painted "Task failed" in the
              // success green. The failure flag decides the colour, not the
              // status of the call that carried it.
              color: s.showFailureStatus ? c.destructive : _statusColor(c));
    Widget statusWord({bool loose = false}) =>
        Row(mainAxisSize: MainAxisSize.min, children: [
          if (s.statusIndicator != null) ...[
            Icon(s.statusIndicator, size: 6, color: c.progress),
            const SizedBox(width: 6),
          ],
          if (loose) Flexible(child: word(ellipsize: true)) else word(),
        ]);
    TextStyle mono(Color col, double sz) => TextStyle(
          color: col,
          fontSize: sz,
          fontFamily: ReevTypography.monoFamily,
          package: 'reev_design',
          fontFamilyFallback: ReevTypography.monoFallback,
        );
    final sub = widget.subLabel?.trim() ?? '';
    final hasSub = sub.isNotEmpty;
    final showSecondary = !hasSub &&
        s.secondaryText != null &&
        !(s.hideSecondaryWhenOpen && _open);
    final primaryRaw = _open && s.expandedPrimaryText != null
        ? s.expandedPrimaryText!
        : s.primaryText;
    // No "Terminal Terminal": a primary that repeats the kind label is empty.
    final primaryStr = hasSub
        ? (sub.length > 120 ? sub.substring(0, 120) : sub)
        : (primaryRaw == s.kindLabel ? '' : primaryRaw);
    final run = s.isRunning;
    final white = const Color(0xFFFFFFFF);
    Color tc(Color normal) => run ? white : normal;
    Widget primary = Text(
      primaryStr,
      maxLines: 1,
      overflow: TextOverflow.ellipsis,
      textDirection: ltr ? TextDirection.ltr : firstStrongDirection(primaryStr),
      style: s.primaryMono
          ? TextStyle(
              color: tc(s.fileChip ? c.subtle : c.subtlest),
              fontFamily: ReevTypography.monoFamily,
              package: 'reev_design',
              fontFamilyFallback: ReevTypography.monoFallback,
            )
          : TextStyle(color: tc(s.fileChip ? c.subtle : c.subtlest)),
    );
    // Original ToolSummaryRow: plain inline row (icon + text), no background or
    // border. Running = shimmer sweeping the whole text; done = static.
    final lead = <Widget>[
      if (s.kindLabel.isNotEmpty)
        Text(
          s.kindLabel,
          style: TextStyle(color: tc(c.subtlest), fontWeight: FontWeight.w500),
        ),
      if (s.kindDetail != null) ...[
        const SizedBox(width: 8),
        Text(
          s.kindDetail!,
          // The reference's AgentNameText: font-mono, font-medium, in the
          // agent's colour. A subagent name is an identifier, not prose.
          style: s.kindDetailTint == null
              ? TextStyle(color: tc(c.subtlest))
              : TextStyle(
                  color: tc(subagentTextColor(s.kindDetailTint!, c.brightness)),
                  fontWeight: FontWeight.w500,
                  fontFamily: ReevTypography.monoFamily,
                  package: 'reev_design',
                  fontFamilyFallback: ReevTypography.monoFallback,
                ),
        ),
      ],
      if (!widget.nameOnly && s.separator && primaryStr.isNotEmpty) ...[
        const SizedBox(width: 8),
        Text('\u00b7', style: TextStyle(color: tc(c.subtlest))),
      ],
      const SizedBox(width: 8),
    ];
    final tail = <Widget>[
      if (!widget.nameOnly && primaryStr.isNotEmpty)
        Flexible(
          // The file the row acted on is the pane's entry point, so the text
          // that names it is the button. A row that names a file wins over a
          // summary action: no renderer sets both, and one tap must not have
          // two meanings.
          child: s.filePath != null && widget.onOpenFile != null
              ? Semantics(
                  button: true,
                  child: GestureDetector(
                    key: ValueKey('tool.openFile.${widget.id}'),
                    behavior: HitTestBehavior.opaque,
                    onTap: () => widget.onOpenFile!(s.filePath!),
                    child: primary,
                  ),
                )
              : s.summaryActionId != null && widget.onSummaryAction != null
                  ? Semantics(
                      button: true,
                      child: GestureDetector(
                        behavior: HitTestBehavior.opaque,
                        onTap: () => widget.onSummaryAction!(s.summaryActionId!),
                        child: primary,
                      ),
                    )
                  : primary,
        ),
      if (!widget.nameOnly && s.primaryTag != null) ...[
        const SizedBox(width: 6),
        Flexible(
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 6),
            decoration: BoxDecoration(
              border: Border.all(color: c.border),
              borderRadius: BorderRadius.circular(999),
            ),
            child: Text(
              s.primaryTag!,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(color: tc(c.subtlest), fontSize: 12),
            ),
          ),
        ),
      ],
      if (!widget.nameOnly && showSecondary) ...[
        const SizedBox(width: 8),
        Flexible(
          child: Text(
            s.secondaryText!,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            textDirection: s.secondaryMono || ltr
                ? TextDirection.ltr
                : firstStrongDirection(s.secondaryText!),
            style: s.secondaryMono
                ? mono(tc(c.subtlest), 12.5)
                : TextStyle(color: tc(c.subtlest)),
          ),
        ),
      ],
    ];
    Widget seg(List<Widget> kids) => ShimmerMask(
          running: run,
          strong: c.foreground,
          child: Row(mainAxisSize: MainAxisSize.min, children: kids),
        );
    // Two layouts, not one row restructured. Below the threshold this builds the
    // row exactly as it was; above it, the header becomes two lines - icon and
    // title, then the status word, clock and chevron - because at 1.5x and up a
    // single line cannot hold both halves on a 412pt phone.
    //
    // The pieces are copied rather than shared on purpose. The first attempt at
    // this shared them, and sharing moved the status word 67pt at 1.0 with
    // nothing else in the frame changed. A copy can drift; a shared builder
    // already did, on the first try, invisibly.
    Widget? stackedHeader() {
      if (MediaQuery.textScalerOf(context).scale(1) <= 1.25) return null;
      final firstLine = <Widget>[
        if (s.icon != null && widget.showIcon) ...[
          Icon(s.icon, size: 16, color: c.subtlest),
          const SizedBox(width: 8),
        ],
        if (!widget.nameOnly &&
            s.fileChip &&
            !hasSub &&
            primaryStr.isNotEmpty) ...[
          seg(lead),
          FileExtIcon(name: primaryStr),
          const SizedBox(width: 6),
          Flexible(child: seg(tail)),
        ] else
          Flexible(child: seg([...lead, ...tail])),
      ];
      final secondLine = <Widget>[
        if (!widget.nameOnly && s.diffCount != null) ...[
          Text.rich(
            TextSpan(
              children: [
                for (final p in s.diffCount!.split(' '))
                  TextSpan(
                    text: p == s.diffCount!.split(' ').first ? p : ' $p',
                    style: TextStyle(
                      color: p.startsWith('-') ? c.destructive : c.success,
                    ),
                  ),
              ],
            ),
            textDirection: TextDirection.ltr,
            style: mono(c.success, 12.5),
          ),
          const SizedBox(width: 8),
        ],
        if (showWord) Flexible(child: statusWord(loose: true)),
        if (s.isRunning && s.startedAt != null) ...[
          const SizedBox(width: 6),
          Flexible(
              child: _Elapsed(
                  since: s.startedAt!, color: c.progress, l: widget.l10n)),
        ],
      ];
      final chevron = !s.hasBody
          ? null
          : AnimatedRotation(
              turns: _open
                  ? (Directionality.of(context) == TextDirection.rtl
                      ? -0.25
                      : 0.25)
                  : 0,
              duration: context.motion.effective(
                const Duration(milliseconds: 200),
              ),
              child: Icon(Icons.chevron_right, size: 16, color: c.subtlest),
            );
      // With no status word to share the line, the chevron rides the title
      // line; alone on a second line it is an empty row with a glyph in it.
      if (chevron != null) {
        if (secondLine.isEmpty) {
          firstLine.add(const SizedBox(width: 4));
          firstLine.add(chevron);
        } else {
          secondLine.add(const SizedBox(width: 4));
          secondLine.add(chevron);
        }
      }
      return Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(mainAxisSize: MainAxisSize.min, children: firstLine),
          if (secondLine.isNotEmpty)
            Row(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.end,
              children: secondLine,
            ),
        ],
      );
    }

    final row = stackedHeader() ??
        Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (s.icon != null && widget.showIcon) ...[
          Icon(s.icon, size: 16, color: c.subtlest),
          const SizedBox(width: 8),
        ],
        if (!widget.nameOnly &&
            s.fileChip &&
            !hasSub &&
            primaryStr.isNotEmpty) ...[
          seg(lead),
          FileExtIcon(name: primaryStr),
          const SizedBox(width: 6),
          Flexible(child: seg(tail)),
        ] else
          Flexible(child: seg([...lead, ...tail])),
        if (!widget.nameOnly && s.diffCount != null) ...[
          const SizedBox(width: 8),
          Text.rich(
            TextSpan(
              children: [
                for (final p in s.diffCount!.split(' '))
                  TextSpan(
                    text: p == s.diffCount!.split(' ').first ? p : ' $p',
                    style: TextStyle(
                      color: p.startsWith('-') ? c.destructive : c.success,
                    ),
                  ),
              ],
            ),
            textDirection: TextDirection.ltr,
            style: mono(c.success, 12.5),
          ),
        ],
        if (showWord) ...[
          const SizedBox(width: 8),
          statusWord(),
        ],
        if (s.isRunning && s.startedAt != null) ...[
          const SizedBox(width: 6),
          _Elapsed(since: s.startedAt!, color: c.progress, l: widget.l10n),
        ],
        // One row per call now carries the chevron itself, so a running or
        // failed card is still expandable from the same line as its name.
        if (s.hasBody) ...[
          const SizedBox(width: 4),
          AnimatedRotation(
            // The chevron points along the reading direction and turns down to
            // open. Icon mirrors chevron_right on its own in a right-to-left
            // layout (IconData.matchTextDirection), so the icon is always
            // chevron_right and only the turn follows the direction: mirrored,
            // a clockwise turn would point it up.
            turns: _open
                ? (Directionality.of(context) == TextDirection.rtl
                    ? -0.25
                    : 0.25)
                : 0,
            duration: context.motion.effective(
              const Duration(milliseconds: 200),
            ),
            child: Icon(Icons.chevron_right, size: 16, color: c.subtlest),
          ),
        ],
      ],
    );
    // The status word is a separate word only when it differs from the kind
    // label: while running they are the same string (execute.tsx:351-360 @82a618d4), and
    // the screen reader should not hear "Running Running".
    final spokenStatus =
        !showWord || s.statusLabel == s.kindLabel ? '' : ' ${s.statusLabel}';
    final header = Semantics(
      // One focus stop per tool call (pane a11y contract): own node, never
      // merged into the turn-group header above it.
      container: true,
      button: s.hasBody,
      label: '${s.kindLabel} ${s.primaryText}$spokenStatus',
      child: InkWell(
        onTap: s.hasBody
            ? _toggle
            : (s.summaryActionId != null && widget.onSummaryAction != null
                ? () => widget.onSummaryAction!(s.summaryActionId!)
                : null),
        child: ConstrainedBox(
          constraints: BoxConstraints(minHeight: widget.rowHeight),
          child: Align(alignment: AlignmentDirectional.centerStart, child: row),
        ),
      ),
    );
    if (s.rowless) {
      return RepaintBoundary(
        child: DefaultTextStyle.merge(
          style: context.typography.base.copyWith(fontSize: 13),
          child: ToolCardBody(spec: s),
        ),
      );
    }
    // Expand and collapse move the same way in every case: one height
    // animation, top-anchored, so the row that was tapped stays exactly where
    // it was and nothing above it shifts. The reference animates the content
    // height over 300ms ease-in-out (ToolLayout.tsx:347-351 @82a618d4). Under reduced
    // motion the swap is one frame, as in the reference's `animation: none`
    // branch. A zero-duration AnimatedSize is not that instant swap: it
    // re-dirties itself during its own layout and throws, so the reduced-motion
    // user would see the transcript fail on every tap. The turn group carries
    // the same guard for the same reason (turn_group.dart).
    final bodyDuration =
        context.motion.effective(const Duration(milliseconds: 300));
    final body = _open && s.hasBody
        ? Padding(
            padding: const EdgeInsets.only(top: 8),
            child: _BodyMemo(
              store: widget.store,
              id: widget.id,
              child: ToolCardBody(
                spec: s,
                children: widget.childrenBody,
              ),
            ),
          )
        : const SizedBox(width: double.infinity);
    final bodySlot = bodyDuration == Duration.zero
        ? body
        : AnimatedSize(
            duration: bodyDuration,
            curve: Curves.easeInOut,
            alignment: Alignment.topCenter,
            child: body,
          );
    return RepaintBoundary(
      child: DefaultTextStyle.merge(
        style: context.typography.base.copyWith(fontSize: 13),
        child: Padding(
          padding: const EdgeInsetsDirectional.symmetric(vertical: 0),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              header,
              // The closed-card note. A card that starts closed can no longer
              // hang a reason off its body, and the reasons that matter most
              // (a prompt that expired with nobody answering it) are exactly
              // the ones a person must not have to go looking for.
              if (s.noteText != null)
                Padding(
                  key: s.noteKey,
                  padding: const EdgeInsetsDirectional.only(start: 24, top: 2),
                  child: Text(
                    s.noteText!,
                    style: TextStyle(color: tc(c.subtlest), fontSize: 12),
                  ),
                ),
              bodySlot,
              if (s.automationTitle != null || s.automationCron != null)
                Padding(
                  padding: const EdgeInsets.only(top: 8),
                  child: AutomationCard(
                    l10n: widget.l10n,
                    summary: AutomationSummary(
                      title: s.automationTitle,
                      cronExpr: s.automationCron,
                      ruleUnit: s.automationRuleUnit,
                      ruleInterval: s.automationRuleInterval,
                      recurring: s.automationRecurring,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// Reference getStatusBadge (tool.tsx:69-73 @82a618d4) + Badge base classes
/// (ui/badge.tsx): 20px tall, fully rounded, 1px transparent border, 8px
/// horizontal padding, 6px gap, font-medium, icon forced to 10px by the
/// badge's own `[&>svg]:size-2.5!` rule. The fill is the `secondary` variant
/// for every state, so it is not status-tinted; only the icon carries colour.
/// Renderer-selected status word and optional error tooltip.
///
/// Reference ToolLayout.tsx:118 @82a618d4 `shouldShowStatusLabel = (showStatusLabel ||
/// showFailureStatus) && statusLabel != null`, with `showStatusLabel`
/// defaulting to false (:97). Each renderer decides: execute.tsx:378-380 @82a618d4 passes
/// only `showFailureStatus={status === "failed"}`, so a live Bash card draws no
/// status word - its kind label already says "Running" (execute.tsx:351-360 @82a618d4) -
/// while send-message, respond-to-coordinator, task-stop, task-output and
/// resume-workflow-run pass `showStatusLabel` and keep their word in every
/// state.
///
/// On failure the word is not a pill. ToolLayout.tsx:241-290 @82a618d4 draws `statusLabel`
/// with `underline decoration-dotted underline-offset-2 cursor-help` and hangs
/// the error off a tooltip: the error text at max-w-96, line-clamp-3,
/// whitespace-pre-wrap, beside a ghost icon button that copies it and swaps
/// CopyIcon for CheckIcon for 1500ms (:226-238, chat.toolCall.copyError /
/// .copyError.copied). The error belongs to the tooltip, never to the word.
class _FailureStatusWord extends StatefulWidget {
  /// Cut the word with an ellipsis instead of letting it run past its box.
  /// Off by default: the single-line header has never cut this word, and at
  /// normal size it must not start.
  final bool ellipsize;
  final String label;
  final String? error;
  final String copyLabel;
  final String copiedLabel;
  final Color color;
  const _FailureStatusWord({
    this.ellipsize = false,
    required this.label,
    this.error,
    required this.copyLabel,
    required this.copiedLabel,
    required this.color,
  });
  @override
  State<_FailureStatusWord> createState() => _FailureStatusWordState();
}

class _FailureStatusWordState extends State<_FailureStatusWord> {
  final _portal = OverlayPortalController();
  final _wordKey = GlobalKey();
  Timer? _hide;
  Timer? _reset;
  bool _copied = false;

  @override
  void dispose() {
    _reset?.cancel();
    _hide?.cancel();
    super.dispose();
  }

  Future<void> _copy() async {
    final err = widget.error;
    if (err == null || err.trim().isEmpty) return;
    await Clipboard.setData(ClipboardData(text: err));
    if (!mounted) return;
    setState(() => _copied = true);
    _reset?.cancel();
    // The reference holds the check for 1500ms (ToolLayout.tsx:226-238 @82a618d4).
    _reset = Timer(const Duration(milliseconds: 1500), () {
      if (mounted) setState(() => _copied = false);
    });
  }

  @override
  Widget build(BuildContext context) {
    final err = widget.error ?? '';
    final word = Text(
      widget.label,
      maxLines: 1,
      overflow: widget.ellipsize ? TextOverflow.ellipsis : null,
      style: TextStyle(
        color: widget.color,
        fontSize: 14,
        decoration: err.isEmpty ? null : TextDecoration.underline,
        decorationStyle: TextDecorationStyle.dotted,
        decorationColor: widget.color,
      ),
    );
    // Nothing to reveal: the reference draws a plain word, no tooltip (:287-289).
    if (err.isEmpty) return word;
    final c = ToolCardTheme.of(context);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    void hideLater() {
      _hide?.cancel();
      _hide = Timer(const Duration(milliseconds: 180), _portal.hide);
    }

    void show() {
      _hide?.cancel();
      _portal.show();
    }

    return OverlayPortal(
      controller: _portal,
      overlayChildBuilder: (ctx) {
        final box = _wordKey.currentContext!.findRenderObject()! as RenderBox;
        final overlay =
            Overlay.of(context).context.findRenderObject()! as RenderBox;
        final origin = box.localToGlobal(Offset.zero, ancestor: overlay);
        return CustomSingleChildLayout(
          delegate: _StatusPopupPosition(origin & box.size, rtl),
          child: MouseRegion(
            onEnter: (_) => _hide?.cancel(),
            onExit: (_) => hideLater(),
            child: TapRegion(
              onTapOutside: (_) => _portal.hide(),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 384),
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    color: c.panel,
                    border: Border.all(color: c.border),
                    borderRadius: BorderRadius.circular(8),
                    boxShadow: const [
                      BoxShadow(
                        color: Color(0x22000000),
                        blurRadius: 12,
                        offset: Offset(0, 4),
                      ),
                    ],
                  ),
                  child: Padding(
                    padding: const EdgeInsets.all(8),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Flexible(
                          child: Text(
                            err,
                            maxLines: 3,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              color: c.foreground,
                              fontSize: 12,
                              height: 1.35,
                            ),
                          ),
                        ),
                        if (widget.copyLabel.isNotEmpty) ...[
                          const SizedBox(width: 8),
                          Tooltip(
                            message:
                                _copied ? widget.copiedLabel : widget.copyLabel,
                            child: IconButton(
                              onPressed: _copy,
                              tooltip: _copied
                                  ? widget.copiedLabel
                                  : widget.copyLabel,
                              constraints: const BoxConstraints(
                                  minWidth: 32, minHeight: 32),
                              padding: EdgeInsets.zero,
                              icon: Padding(
                                padding: const EdgeInsets.all(4),
                                child: Icon(
                                  _copied ? Icons.check : Icons.copy,
                                  size: 12,
                                  color: _copied ? c.success : c.subtle,
                                ),
                              ),
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
      child: MouseRegion(
        key: _wordKey,
        cursor: SystemMouseCursors.help,
        onEnter: (_) => show(),
        onExit: (_) => hideLater(),
        child: FocusableActionDetector(
          onShowFocusHighlight: (focused) => focused ? show() : hideLater(),
          shortcuts: const {
            SingleActivator(LogicalKeyboardKey.enter): ActivateIntent()
          },
          actions: {
            ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) {
              _portal.isShowing ? _portal.hide() : show();
              return null;
            })
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => _portal.isShowing ? _portal.hide() : show(),
            child: word,
          ),
        ),
      ),
    );
  }
}

class _StatusPopupPosition extends SingleChildLayoutDelegate {
  final Rect target;
  final bool rtl;
  _StatusPopupPosition(this.target, this.rtl);
  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      BoxConstraints(maxWidth: (constraints.maxWidth - 16).clamp(0, 384));
  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final left = (rtl ? target.right - childSize.width : target.left).clamp(
        8.0, (size.width - childSize.width - 8).clamp(8.0, double.infinity));
    final above = target.top - childSize.height - 6;
    final top = above >= 8 ? above : target.bottom + 6;
    return Offset(
        left,
        top.clamp(8.0,
            (size.height - childSize.height - 8).clamp(8.0, double.infinity)));
  }

  @override
  bool shouldRelayout(_StatusPopupPosition old) =>
      old.target != target || old.rtl != rtl;
}

class ToolCardBody extends StatelessWidget {
  final ToolCardSpec spec;
  final Widget? children;
  const ToolCardBody({super.key, required this.spec, this.children});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = ToolStrings(
      Directionality.of(context) == TextDirection.rtl ? 'ar' : 'en',
    );
    TextStyle mono(Color col) => TextStyle(
          color: col,
          fontSize: 13,
          height: 20 / 13,
          fontFamily: ReevTypography.monoFamily,
          package: 'reev_design',
          fontFamilyFallback: ReevTypography.monoFallback,
        );
    final kids = <Widget>[];
    switch (spec.bodyKind) {
      case BodyKind.sections:
        if (spec.bodyData.cast<List<String>>().any(
              (s) => const {'kv', 'result', 'list', 'image', 'plain'}
                  .contains(s[2]),
            )) {
          return _CuaSections(sections: spec.bodyData.cast<List<String>>());
        }
        return _TreeIndent(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final s in spec.bodyData.cast<List<String>>())
                Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (s[0].isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 6),
                          child: Text(
                            s[0],
                            style: TextStyle(
                              color: c.subtlest,
                              fontSize: 12,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        ),
                      Container(
                        width: double.infinity,
                        constraints: BoxConstraints(
                          maxHeight: s[2] == 'code' ? 288 : 400,
                        ),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 16,
                          vertical: 12,
                        ),
                        decoration: BoxDecoration(
                          color: s[2] == 'code' ? c.card : c.panel,
                          borderRadius: BorderRadius.circular(
                            s[2] == 'code' ? 12 : 8,
                          ),
                          border: Border.all(
                            color: s[2] == 'error'
                                ? c.destructive.withValues(alpha: 0.4)
                                : c.border,
                          ),
                        ),
                        child: SingleChildScrollView(
                          child: SelectableText(
                            s[1],
                            textDirection: (s[2] == 'mono' || s[2] == 'code')
                                ? TextDirection.ltr
                                : firstStrongDirection(s[1]),
                            style: (s[2] == 'mono' || s[2] == 'code')
                                ? mono(s[2] == 'mono' ? c.subtle : c.foreground)
                                : TextStyle(
                                    color: s[2] == 'subtle'
                                        ? c.subtle
                                        : c.foreground,
                                    fontSize: 13,
                                    height: 20 / 13,
                                  ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
            ],
          ),
        );
      case BodyKind.execute:
        return _ExecutePanel(spec: spec, l: l);
      case BodyKind.offpeak:
        return OffPeakTaskCard(
          title: spec.bodyData[0] as String,
          statusLine: spec.bodyData[1] as String,
          openLabel: spec.bodyData[2] as String,
        );
      case BodyKind.runs:
        return WorkflowRunsBody(rows: spec.bodyData.cast<List<String>>());
      case BodyKind.mcp:
        return McpBody(spec: spec, l: l);
      case BodyKind.children:
        return children ?? const SizedBox.shrink();
      case BodyKind.diff:
        kids.add(
          DiffView(
            hunks: spec.bodyData.cast<DiffHunk>(),
            path: spec.filePath,
            labels: l.diffLabels,
          ),
        );
      case BodyKind.todo:
        return ReevFakeGlass(
          borderRadius: BorderRadius.circular(20),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
          child: TodoList(items: spec.bodyData.cast<Map<String, String>>()),
        );
      case BodyKind.keyValue:
        kids.add(KeyValueTable(rows: spec.bodyData.cast<List<String>>()));
        if ((spec.bodyText ?? '').isNotEmpty)
          kids.add(CappedText(text: spec.bodyText!, mono: true, l: l));
      case BodyKind.code:
        if ((spec.bodyText ?? '').isNotEmpty)
          kids.add(CappedText(text: spec.bodyText!, mono: true, l: l));
      case BodyKind.text:
        if ((spec.bodyText ?? '').isNotEmpty)
          kids.add(CappedText(text: spec.bodyText!, mono: false, l: l));
      default:
        break;
    }
    if (spec.truncated) {
      kids.add(
        Text(
          spec.truncatedNote(l),
          style: TextStyle(color: c.warning, fontSize: 11),
        ),
      );
    }
    if (spec.errorText != null && spec.errorText!.isNotEmpty) {
      kids.add(
        Container(
          padding: const EdgeInsets.all(8),
          decoration: BoxDecoration(
            color: c.destructive.withValues(alpha: 0.1),
            borderRadius: BorderRadius.circular(8),
          ),
          child: SelectableText(
            spec.errorText!,
            textDirection: TextDirection.ltr,
            style: mono(c.destructive),
          ),
        ),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: kids,
    );
  }
}

/// Original ExecuteCommand + ExecuteOutput: `space-y-3 rounded-xl border bg-panel px-4 py-3`.
class _ExecutePanel extends StatefulWidget {
  final ToolCardSpec spec;
  final ToolStrings l;
  const _ExecutePanel({required this.spec, required this.l});
  @override
  State<_ExecutePanel> createState() => _ExecutePanelState();
}

class _ExecutePanelState extends State<_ExecutePanel> {
  bool _full = false;
  _BodyMemo? _memo;

  @override
  void initState() {
    super.initState();
    _memo = _BodyMemo.maybeOf(context);
    _full = _memo?.read('full') ?? false;
  }
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final s = widget.spec;
    final cmd = s.bodyData.isNotEmpty ? s.bodyData.first as String : '';
    TextStyle mono(Color col) => TextStyle(
          color: col,
          fontSize: 14,
          height: 20 / 14,
          fontFamily: ReevTypography.monoFamily,
          package: 'reev_design',
          fontFamilyFallback: ReevTypography.monoFallback,
        );
    var out = s.bodyText ?? '';
    if (out.length > kPreviewChars)
      out = out.substring(out.length - kPreviewChars);
    final long = cmd.split('\n').length > 3 || cmd.length > 180;
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: ReevFakeGlass(
        borderRadius: BorderRadius.circular(20),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Directionality(
          textDirection: TextDirection.ltr,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (cmd.isNotEmpty)
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(r'$ ', style: mono(c.subtlest)),
                    Expanded(
                      child: ConstrainedBox(
                        constraints: BoxConstraints(
                          maxHeight: _full ? 200 : 60,
                        ),
                        child: SingleChildScrollView(
                          physics: _full
                              ? null
                              : const NeverScrollableScrollPhysics(),
                          child: Text(
                            cmd,
                            maxLines: _full ? null : 3,
                            overflow: _full ? null : TextOverflow.ellipsis,
                            style: mono(c.foreground),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              if (long)
                Semantics(
                  button: true,
                  expanded: _full,
                  child: InkWell(
                    onTap: () {
                      setState(() => _full = !_full);
                      _memo?.write('full', _full);
                    },
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(minHeight: 44),
                      child: Align(
                        alignment: AlignmentDirectional.centerStart,
                        child: Text(
                          _full
                              ? widget.l.t('collapse')
                              : widget.l.t('showFullCommand'),
                          style: TextStyle(color: c.subtlest, fontSize: 13),
                        ),
                      ),
                    ),
                  ),
                ),
              const SizedBox(height: 12),
              ShaderMask(
                blendMode: BlendMode.dstIn,
                shaderCallback: (r) => LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: const [
                    Color(0xFFFFFFFF),
                    Color(0xFFFFFFFF),
                    Color(0x00FFFFFF),
                  ],
                  stops: [
                    0,
                    (1 - 24 / (r.height == 0 ? 1 : r.height)).clamp(0.0, 1.0),
                    1,
                  ],
                ).createShader(r),
                child: _ExecuteOutput(
                  // The reference draws "No output." only once the row has
                  // stopped (execute.tsx:318-326 @82a618d4). A row waiting for
                  // approval or still receiving its arguments has not run
                  // either, and it was claiming to have produced nothing.
                  text: out.isEmpty
                      ? (s.status == CardStatus.done ||
                              s.status == CardStatus.failed ||
                              s.status == CardStatus.stopped
                          ? widget.l.t('noOutput')
                          : '')
                      : out,
                  running: s.isRunning,
                  style: mono(c.subtle).copyWith(fontSize: 14),
                ),
              ),
              if (s.truncated)
                Text(
                  s.truncatedNote(widget.l),
                  style: TextStyle(color: c.warning, fontSize: 11),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// The Bash card's output window: five lines tall, pinned to the bottom while
/// the command runs, and frozen the moment the reader scrolls up - ported from
/// ExecuteOutput.tsx.
///
/// The freeze is not a nicety. A tail window grows every few hundred
/// milliseconds; without it, a reader who scrolls back to read earlier output
/// is yanked to the bottom on the next frame. Returning to within 8px of the
/// bottom resumes following, which is the reference's own threshold.
class _ExecuteOutput extends StatefulWidget {
  const _ExecuteOutput({
    required this.text,
    required this.running,
    required this.style,
  });

  final String text;
  final bool running;
  final TextStyle style;

  @override
  State<_ExecuteOutput> createState() => _ExecuteOutputState();
}

class _ExecuteOutputState extends State<_ExecuteOutput> {
  final ScrollController _scroll = ScrollController();

  /// Pinning only starts once the row has actually run, so a finished row does
  /// not jump to the bottom on mount (ExecuteOutput.tsx `hasStreamed`).
  bool _hasStreamed = false;

  /// The text the reader froze on, or null while following.
  String? _frozen;

  double _previous = 0;

  bool get _following => _frozen == null;
  String get _display => _frozen ?? widget.text;

  bool get _atBottom {
    if (!_scroll.hasClients) return true;
    final p = _scroll.position;
    return p.maxScrollExtent - p.pixels <= 8;
  }

  @override
  void initState() {
    super.initState();
    _hasStreamed = widget.running;
    _scroll.addListener(_onScroll);
    // A window that opens while the command is already running starts at the
    // bottom, not the top: the preview is a tail, and a head-first view of a
    // tail is exactly the failure this card must not have.
    if (_hasStreamed) _pinToBottom();
  }

  void _pinToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) return;
      _scroll.jumpTo(_scroll.position.maxScrollExtent);
      _previous = _scroll.position.pixels;
    });
  }

  @override
  void didUpdateWidget(covariant _ExecuteOutput old) {
    super.didUpdateWidget(old);
    if (widget.running) _hasStreamed = true;
    if (!_hasStreamed || !_following) return;
    _pinToBottom();
  }

  void _onScroll() {
    if (!_scroll.hasClients) return;
    final pixels = _scroll.position.pixels;
    // Freeze on any position away from the bottom while the command runs. The
    // reference also compares against the previous offset, which exists to keep
    // a shrinking tail window from reading as a user scroll; our window only
    // grows while running and freezing stops when it stops, so the simpler
    // test is the safe one here.
    if (widget.running && _hasStreamed && _following && !_atBottom) {
      setState(() => _frozen = _display);
    } else if (!_following && _atBottom) {
      setState(() => _frozen = null);
    }
    _previous = pixels;
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: 100),
        child: SingleChildScrollView(
          // The reference's own id for this viewport (ExecuteOutput.tsx).
          key: const Key('bash-output-scroll'),
          controller: _scroll,
          child: SizedBox(
            width: double.infinity,
            child: Text(
              _display,
              // Two ids for one element, as in the reference: the running
              // window and the settled result are told apart by tests.
              key: Key(widget.running
                  ? 'bash-output-preview-full'
                  : 'bash-result-output'),
              style: widget.style,
            ),
          ),
        ),
      );
}

/// Never puts a huge string in one Text: preview is capped, "show more" pages in.
class CappedText extends StatefulWidget {
  final String text;
  final bool mono;

  /// The card's own strings. Not defaulted: this body used to hold a private
  /// `ToolStrings('en')`, so "Show more" and the copy tooltip stayed English
  /// inside an Arabic card and no test that asserts the strings it was handed
  /// could see it.
  final ToolStrings l;
  const CappedText({
    super.key,
    required this.text,
    required this.mono,
    required this.l,
  });
  @override
  State<CappedText> createState() => _CappedTextState();
}

class _CappedTextState extends State<CappedText> {
  int _limit = kPreviewChars;
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final t = widget.text;
    final shown = t.length > _limit ? t.substring(0, _limit) : t;
    final l = widget.l;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Container(
          constraints: const BoxConstraints(maxHeight: 320),
          padding: const EdgeInsets.all(8),
          color: widget.mono ? c.codeBg : null,
          child: SingleChildScrollView(
            child: SelectableText(
              shown,
              textDirection: widget.mono ? TextDirection.ltr : null,
              style: widget.mono
                  ? TextStyle(
                      color: c.foreground,
                      fontSize: 12,
                      fontFamily: ReevTypography.monoFamily,
                      package: 'reev_design',
                      fontFamilyFallback: ReevTypography.monoFallback,
                    )
                  : TextStyle(color: c.foreground, fontSize: 12),
            ),
          ),
        ),
        if (t.length > _limit)
          TextButton(
            style: TextButton.styleFrom(minimumSize: const Size(44, 44)),
            onPressed: () => setState(() => _limit += kPreviewChars),
            child: Text('${l.t('showMore')} (${t.length - _limit})'),
          ),
        Align(
          alignment: AlignmentDirectional.centerEnd,
          child: IconButton(
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            tooltip: l.t('copy'),
            icon: Icon(Icons.copy, size: 14, color: c.subtle),
            onPressed: () => Clipboard.setData(ClipboardData(text: t)),
          ),
        ),
      ],
    );
  }
}

class DiffView extends StatelessWidget {
  final List<DiffHunk> hunks;

  /// The file the patch is for. Its extension is the only input to the language
  /// the rows are coloured in, which is the reference's own rule: the inline
  /// diff infers the language from the patch path (EditInlineDiffContent.tsx:
  /// 71-83) and never from the lines themselves.
  final String? path;

  /// Counted notes for the preview; [ToolStrings.diffLabels] for the ambient
  /// locale.
  final ReevDiffLabels labels;

  const DiffView({
    super.key,
    required this.hunks,
    this.path,
    this.labels = const ReevDiffLabels(),
  });

  /// The body stops growing here and scrolls inside this height.
  static const double maxHeight = 240;

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final lines = <String>[];
    for (final h in hunks) {
      lines.add('@@ -${h.oldStart} +${h.newStart} @@');
      lines.addAll(h.lines);
    }
    final highlighter = KeywordHighlighter(
      const <String>[],
      language: KeywordHighlighter.languageForPath(path),
    );
    // The reference's inline diff is the lightweight preview with spans inside
    // it, so this composes the same two pieces.
    return ReevFakeGlass(
      borderRadius: BorderRadius.circular(20),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: maxHeight),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(19),
          child: ReevLightweightDiffPreview(
            lines: lines,
            fontSize: 11.5,
            // No gutter. The preview's numbers are row indices inside the hunk,
            // not lines in the file - the header already carries the real
            // position ("@@ -18 +18 @@") - and a number that is wrong about what
            // it counts is worse than no number. It also costs 48px of a 390px
            // card, which is the end of every long line.
            showLineNumbers: false,
            // A card is read, not scrolled sideways: a clipped line looks like a
            // rendering bug, and nobody discovers a horizontal scroll inside a
            // card. Long lines wrap instead, the row grows by the lines it takes,
            // and the 240 cap above turns into a vertical scroll.
            wrapLongLines: true,
            // Content-sized up to the cap. With wrapping on, the preview's
            // shrink-wrapped list scrolls vertically (the clipped path pins
            // NeverScrollableScrollPhysics, this one does not), so a tall diff
            // stays reachable inside the card.
            shrinkWrap: true,
            // The card's glass is the surface; an opaque preview background
            // would cover it.
            background: Colors.transparent,
            labels: labels,
            spanBuilder: (content, index, base) =>
                _spans(context, content, base, highlighter, c.subtle),
          ),
        ),
      ),
    );
  }

  /// One row's syntax spans, drawn on the diff's own text style. The add/remove
  /// colour stays on the row background, so the glyphs keep the token colours
  /// the code viewer uses. A hunk header is not code and keeps the subtle ink
  /// it had.
  List<InlineSpan>? _spans(
    BuildContext context,
    String content,
    TextStyle base,
    KeywordHighlighter highlighter,
    Color subtle,
  ) {
    if (content.startsWith('@@')) {
      return [TextSpan(text: content, style: base.copyWith(color: subtle))];
    }
    final spans = highlighter.highlightLine(content);
    if (spans.isEmpty) return null;
    final out = <InlineSpan>[];
    var i = 0;
    for (final s in spans) {
      final a = s.start.clamp(0, content.length);
      final b = s.end.clamp(a, content.length);
      if (a > i) out.add(TextSpan(text: content.substring(i, a)));
      if (b > a) {
        out.add(
          TextSpan(
            text: content.substring(a, b),
            style: _tokenStyle(context, s.kind, base),
          ),
        );
      }
      i = b;
    }
    if (i < content.length) out.add(TextSpan(text: content.substring(i)));
    return out;
  }

  /// The token's ink, weight and slant from the one place that owns them
  /// ([codeSpanStyle]), applied to the diff's own size and leading.
  TextStyle _tokenStyle(
    BuildContext context,
    CodeTokenKind kind,
    TextStyle base,
  ) {
    final token = codeSpanStyle(context, kind);
    return base.copyWith(
      color: token.color,
      fontWeight: token.fontWeight,
      fontStyle: token.fontStyle,
    );
  }
}

class TodoList extends StatelessWidget {
  final List<Map<String, String>> items;
  const TodoList({super.key, required this.items});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    // The reference draws the steps on their own rounded surface inside the
    // card - `space-y-1 rounded-xl bg-surface px-3 py-2` (todo.tsx:71) - not on
    // the card background (report row 80). The completed/total counter the row
    // also asks for is already the card's secondary text
    // (builders.dart:410), so only the panel is missing here.
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      decoration: BoxDecoration(
        color: c.surface,
        borderRadius: BorderRadius.circular(12),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (final t in items)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 2),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Icon(
                  t['status'] == 'completed'
                      ? Icons.check_circle_outline
                      : t['status'] == 'in_progress'
                          ? Icons.arrow_forward
                          : Icons.circle_outlined,
                  size: 14,
                  color: t['status'] == 'completed' ? c.success : c.subtlest,
                ),
                const SizedBox(width: 6),
                // no truncation: todo text wraps fully
                Expanded(
                  child: Text(
                    t['content'] ?? '',
                    style: TextStyle(
                      color: t['status'] == 'completed'
                          ? c.subtlest
                          : t['status'] == 'in_progress'
                              ? c.foreground
                              : c.subtle,
                      decoration: t['status'] == 'completed'
                          ? TextDecoration.lineThrough
                          : null,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class KeyValueTable extends StatelessWidget {
  final List<List<String>> rows;
  const KeyValueTable({super.key, required this.rows});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final r in rows)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    width: 90,
                    child: Text(
                      r[0],
                      style: TextStyle(
                        color: c.subtle,
                        fontSize: 11.5,
                        fontFamily: ReevTypography.monoFamily,
                        package: 'reev_design',
                        fontFamilyFallback: ReevTypography.monoFallback,
                      ),
                    ),
                  ),
                  Expanded(
                    child: Text(
                      r[1].length > 600 ? '${r[1].substring(0, 600)}…' : r[1],
                      style: TextStyle(
                        color: c.foreground,
                        fontSize: 11.5,
                        fontFamily: ReevTypography.monoFamily,
                        package: 'reev_design',
                        fontFamilyFallback: ReevTypography.monoFallback,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}

/// Group parent card (Terminal / Explore / Changes).
/// Original Explore/agent body: `ml-2 space-y-2 border-l pl-3.5`.
class _TreeIndent extends StatelessWidget {
  final Widget child;
  const _TreeIndent({required this.child});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Padding(
      padding: const EdgeInsetsDirectional.only(start: 8),
      child: Container(
        padding: const EdgeInsetsDirectional.only(start: 14),
        decoration: BoxDecoration(
          border: BorderDirectional(start: BorderSide(color: c.border)),
        ),
        child: child,
      ),
    );
  }
}

/// Animated-gradient-text approximation for the running kind label: a soft
/// highlight sweeps across. Static when animations are disabled.
/// Original `.animated-gradient-text`: the running row's text is the strong
/// foreground colour with a soft (22% alpha) dip band sweeping left to right.
/// linear-gradient(90deg, strong 0, strong 34%, soft 50%, strong 66%, strong 100%),
/// background-size 300%, keyframes 0% pos 100%, 50% pos 0%, 100% pos 0% over
/// 4s linear infinite (6s under 768px). The dip crosses the text in the first
/// half of the cycle, then the text rests at full strength.
class ShimmerMask extends StatefulWidget {
  final bool running;
  final Color strong;
  final Widget child; // text drawn in any opaque colour
  const ShimmerMask({
    super.key,
    required this.running,
    required this.strong,
    required this.child,
  });
  @override
  State<ShimmerMask> createState() => _ShimmerMaskState();
}

class _ShimmerMaskState extends State<ShimmerMask>
    with SingleTickerProviderStateMixin {
  AnimationController? _ctl;
  bool get _on =>
      widget.running &&
      !(MediaQuery.maybeOf(context)?.disableAnimations ?? false);
  Duration get _dur {
    final w = MediaQuery.maybeOf(context)?.size.width ?? 1000;
    return Duration(seconds: w <= 767 ? 6 : 4);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _sync();
  }

  @override
  void didUpdateWidget(ShimmerMask old) {
    super.didUpdateWidget(old);
    _sync();
  }

  void _sync() {
    if (_on) {
      if (_ctl == null) {
        _ctl = AnimationController(vsync: this, duration: _dur)..repeat();
      } else if (_ctl!.duration != _dur) {
        _ctl!.duration = _dur;
        _ctl!.repeat();
      }
    } else {
      _ctl?.dispose();
      _ctl = null;
    }
  }

  @override
  void dispose() {
    _ctl?.dispose();
    super.dispose();
  }

  /// Dip position for cycle fraction t (css keyframes 100% -> 0% -> 0%).
  static double positionAt(double t) => t < 0.5 ? 1 - 2 * t : 0;

  @override
  Widget build(BuildContext context) {
    final ctl = _ctl;
    if (ctl == null) return widget.child;
    final soft = widget.strong.withValues(alpha: 0.22);
    return AnimatedBuilder(
      animation: ctl,
      child: widget.child,
      builder: (_, child) => ShaderMask(
        blendMode: BlendMode.srcIn,
        shaderCallback: (r) {
          final w = r.width;
          final pos = positionAt(ctl.value);
          final rect = Rect.fromLTWH(
            r.left - 2 * w * pos,
            r.top,
            3 * w,
            r.height,
          );
          return LinearGradient(
            colors: [
              widget.strong,
              widget.strong,
              soft,
              widget.strong,
              widget.strong,
            ],
            stops: const [0, 0.34, 0.5, 0.66, 1],
          ).createShader(rect, textDirection: TextDirection.ltr);
        },
        child: child,
      ),
    );
  }
}

enum ExploreBucket { search, fetch, list, file }

ExploreBucket exploreBucketOf(ToolCallRow r) {
  final fam = familyOf(r.toolName);
  if (fam == ToolFamily.webFetch) return ExploreBucket.fetch;
  if (fam == ToolFamily.search) return ExploreBucket.search;
  final i = effectiveInput(r);
  final cmd = '${i['command'] ?? ''}'.toLowerCase();
  final fp = r.toolName.toLowerCase();
  if (RegExp(r'(^|\s)(rg|grep|ripgrep|git\s+grep)(\s|$)').hasMatch(cmd) ||
      RegExp(r'(grep|search|fetch)').hasMatch(fp)) return ExploreBucket.search;
  if (RegExp(r'(^|\s)(ls|find|tree|dir)(\s|$)').hasMatch(cmd) ||
      RegExp(r'(glob|find|list|tree|dir|ls)').hasMatch(fp))
    return ExploreBucket.list;
  return ExploreBucket.file;
}

/// Port of formatExploreSummary: "2 fetches, 3 searches, 1 list, 4 files".
String exploreSummary(List<ToolCallRow> rows, ToolStrings l) {
  final n = {for (final b in ExploreBucket.values) b: 0};
  for (final r in rows) {
    n[exploreBucketOf(r)] = n[exploreBucketOf(r)]! + 1;
  }
  String lbl(ExploreBucket b, int c) => l.t('${b.name}${c == 1 ? '1' : 'N'}');
  final parts = [
    for (final b in [
      ExploreBucket.fetch,
      ExploreBucket.search,
      ExploreBucket.list,
      ExploreBucket.file,
    ])
      if (n[b]! > 0) '${n[b]} ${lbl(b, n[b]!)}',
  ];
  return parts.isEmpty ? l.t('emptyExplore') : parts.join(', ');
}

class ToolGroupCard extends StatelessWidget {
  final RowGroup group;
  final ToolRendererRegistry registry;
  final ToolContext ctx;
  final OpenStateStore? store;
  final void Function(String)? onSummaryAction;

  /// Children supplied by a host that renders the rows itself. Null keeps the
  /// package's own cards, which is what the headless path and the tests use.
  /// The app passes its own renderer here, so a grouped run still goes through
  /// the app's cards, its actions and its readOnly gate instead of a second,
  /// simpler card built from the package registry.
  final Widget Function(BuildContext context, List<ToolCallRow> rows)?
      childBuilder;
  const ToolGroupCard({
    super.key,
    required this.group,
    required this.registry,
    required this.ctx,
    this.store,
    this.onSummaryAction,
    this.childBuilder,
  });
  @override
  Widget build(BuildContext context) {
    final l = ctx.l10n;
    final running = group.inProgress;
    final st = running ? CardStatus.running : CardStatus.done;
    late final String label;
    late final String summary;
    String? collapsedRunning;
    String? extra;
    IconData icon;
    switch (group.kind) {
      case GroupKind.explore:
        label = l.t('explore');
        summary = exploreSummary(group.rows, l);
        icon = Icons.search;
        if (running) {
          // original: while running, collapsed row shows the latest child summary
          final cs = registry.build(group.rows.last, ctx);
          final t = cs.primaryText.isNotEmpty
              ? cs.primaryText
              : (cs.secondaryText ?? '');
          collapsedRunning = '${cs.kindLabel} $t'.trim();
        }
      case GroupKind.execute:
        label = l.t('terminal');
        summary = '${group.rows.length} ${l.t('commands')}';
        icon = Icons.terminal;
      case GroupKind.cua:
        final loc = l.locale;
        final latest = group.rows.lastWhere(
          (r) =>
              r.status != ToolRowStatus.running &&
              r.status != ToolRowStatus.inputStreaming,
          orElse: () => group.rows.last,
        );
        final cs = cuaSummary(latest, loc);
        label = running ? cs.appName : cuaT(loc, 'GroupCompletedLabel');
        final n = group.rows.length;
        summary = running ? cs.description : '';
        extra = '\u00b7 ${cuaT(loc, 'GroupEvent', {'count': n})}';
        icon = Icons.mouse_outlined;
      case GroupKind.changes:
        label = l.t('changes');
        summary = '${group.rows.length} ${l.t('files')}';
        icon = Icons.edit_outlined;
    }
    // A closed group builds no children, so the one thing it can say about a
    // child that still needs the person is on its own summary line. Pick the
    // child by the condition, not by position: the newest child that is not
    // finished - still running, still waiting on an answer, or carrying a note
    // that says something did not run - and fall back to the latest child only
    // when every child is done. In practice the unresolved row is the last one;
    // writing the condition rather than the position is what keeps the group
    // honest on the day it is not.
    String? collapsedNote;
    var anyUnresolved = false;
    for (final r in group.rows.reversed) {
      final cs = registry.build(r, ctx);
      // A note is the one thing on a child that has no other surface: a running
      // child already speaks through the group's live summary line, a failed
      // one through its status word, a pending approval through the dock in
      // pending_approvals.dart. A note exists because the host had something to
      // say that the package could not know to draw, so a note is the only
      // reason a group has to open itself. It is a general condition on the row,
      // not a test for one error code.
      final note = r.noteText ?? cs.noteText;
      final unresolved = note != null && note.isNotEmpty;
      if (!unresolved) {
        continue;
      }
      anyUnresolved = true;
      collapsedNote ??= note;
      break;
    }
    final spec = ToolCardSpec(
      icon: icon,
      kindLabel: label,
      primaryText: collapsedRunning ?? summary,
      expandedPrimaryText: summary,
      secondaryText: collapsedNote ?? extra,
      // A group opens by itself while a child still needs the person, and only
      // then: a run whose last command expired with nobody answering it is not
      // a finished run, and the row that says so is inside the group. The
      // condition is "some child is unresolved", not "this child carries this
      // code", so any future unresolved state gets the same treatment. What the
      // person chose is in the store and still wins - widgets.dart's
      // _openByDefault only decides the first frame.
      autoOpen: anyUnresolved,
      separator: group.kind == GroupKind.explore,
      status: st,
      statusLabel: statusLabel(st, l),
      bodyKind: BodyKind.children,
      bodyText: ' ',
      isRunning: running,
      forceLtr: false,
    );
    return ToolCard(
      key: ValueKey(group.key),
      id: group.key,
      spec: spec,
      l10n: ctx.l10n,
      store: store,
      childrenBody: _TreeIndent(
        child: childBuilder?.call(context, group.rows) ??
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final r in group.rows)
                  ToolCard(
                    key: ValueKey(r.toolCallId),
                    id: r.toolCallId,
                    spec: registry.build(r, ctx),
                    l10n: ctx.l10n,
                    store: store,
                    showIcon: group.kind == GroupKind.cua,
                    onSummaryAction: onSummaryAction,
                  ),
              ],
            ),
      ),
    );
  }
}

/// Renders a whole row list: grouping + cards.
class ToolRowList extends StatelessWidget {
  final List<ToolCallRow> rows;
  final ToolRendererRegistry registry;
  final ToolContext ctx;
  final GroupSettings settings;
  final bool segmentRunning;
  final OpenStateStore? store;
  final void Function(String)? onSummaryAction;

  /// Host state for the "Worked for N s" wrapper. Null = no wrapper.
  final TurnInfo? turn;

  /// Plain compact rows: icon + tool name, 28px tall, no gaps.
  final bool nameOnly;
  final bool showToolCount;
  const ToolRowList({
    super.key,
    required this.rows,
    required this.registry,
    required this.ctx,
    this.settings = const GroupSettings(),
    this.segmentRunning = false,
    this.store,
    this.onSummaryAction,
    this.turn,
    this.nameOnly = true,
    this.showToolCount = true,
  });
  @override
  Widget build(BuildContext context) {
    final items = groupRows(
      rows,
      settings: settings,
      segmentRunning: segmentRunning,
    );
    final list = Column(
      children: [
        for (final it in items)
          switch (it) {
            SingleRow(:final row) => ToolCard(
                key: ValueKey(row.toolCallId),
                id: row.toolCallId,
                spec: registry.build(row, ctx),
                l10n: ctx.l10n,
                nameOnly: nameOnly,
                subLabel: row.subLabel,
                rowHeight: 28,
                store: store,
                onSummaryAction: onSummaryAction,
              ),
            RowGroup() => ToolGroupCard(
                key: ValueKey(it.key),
                group: it,
                registry: registry,
                ctx: ctx,
                store: store,
                onSummaryAction: onSummaryAction,
              ),
          },
      ],
    );
    final t = turn;
    if (t == null) return list;
    return TurnGroupHeader(
      state: t.state,
      duration: t.duration,
      defaultOpen: t.defaultOpen,
      toolCount: rows.length,
      showToolCount: showToolCount,
      l10n: ctx.l10n,
      child: list,
    );
  }
}

/// Host-supplied state for the turn wrapper.
class TurnInfo {
  final TurnState state;
  final Duration? duration;
  final bool defaultOpen;
  const TurnInfo(this.state, {this.duration, this.defaultOpen = false});
}

/// Original file-type icon (Material Icon Theme SVG, mapped by reev_file_icons).
class FileExtIcon extends StatelessWidget {
  final String name;
  final bool isDirectory;
  const FileExtIcon({super.key, required this.name, this.isDirectory = false});
  @override
  Widget build(BuildContext context) => ExcludeSemantics(
        child: ReevFileIcon(path: name, isDirectory: isDirectory, size: 16),
      );
}

bool _looksLikeJson(String v) {
  final t = v.trim();
  if (!(t.startsWith('{') || t.startsWith('['))) return false;
  try {
    jsonDecode(t);
    return true;
  } catch (_) {
    return false;
  }
}

bool _isCompact(String v) {
  final t = v.trim();
  return t.isNotEmpty &&
      t.length <= 160 &&
      !t.contains('\n') &&
      !_looksLikeJson(t);
}

/// Original McpToolCallBlock body: result first (compact text, or a "Result"
/// code panel with wrap + copy), error in a destructive surface, then a
/// transparent "View call details" collapsible with Description and Parameters.
class McpBody extends StatefulWidget {
  final ToolCardSpec spec;
  final ToolStrings l;
  const McpBody({super.key, required this.spec, required this.l});
  @override
  State<McpBody> createState() => _McpBodyState();
}

class _McpBodyState extends State<McpBody> {
  bool _details = false, _wrap = true, _copied = false;
  _BodyMemo? _memo;

  @override
  void initState() {
    super.initState();
    _memo = _BodyMemo.maybeOf(context);
    _details = _memo?.read('details') ?? false;
    _wrap = _memo?.read('wrap') ?? true;
  }

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = widget.l;
    final spec = widget.spec;
    final desc = spec.bodyData.isNotEmpty ? spec.bodyData[0] as String? : null;
    final params = spec.bodyData.length > 1 ? spec.bodyData[1] : null;
    final result = (spec.bodyText ?? '').trim();
    final err = spec.errorText;
    final hasDetails = (desc != null && desc.isNotEmpty) || params != null;
    TextStyle mono(Color col) => TextStyle(
          color: col,
          fontSize: 12,
          height: 18 / 12,
          fontFamily: ReevTypography.monoFamily,
          package: 'reev_design',
          fontFamilyFallback: ReevTypography.monoFallback,
        );
    Widget panel(Widget child) => ReevFakeGlass(
          borderRadius: BorderRadius.circular(20),
          padding: EdgeInsets.zero,
          child: child,
        );
    Widget heading(String t, Color col) => Text(
          t,
          style:
              TextStyle(color: col, fontWeight: FontWeight.w500, fontSize: 12),
        );

    final kids = <Widget>[];
    if (err != null && err.isNotEmpty) {
      kids.add(
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              l.t('mcpResult'),
              style: TextStyle(
                color: c.destructive,
                fontWeight: FontWeight.w500,
              ),
            ),
            const SizedBox(height: 6),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              decoration: BoxDecoration(
                color: c.destructive.withValues(alpha: 0.1),
                borderRadius: BorderRadius.circular(12),
              ),
              child: SelectableText(
                err,
                style: TextStyle(color: c.destructive),
              ),
            ),
          ],
        ),
      );
    } else if (result.isNotEmpty && _isCompact(result)) {
      kids.add(
        panel(
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: SelectableText(result, style: TextStyle(color: c.subtle)),
          ),
        ),
      );
    } else if (result.isNotEmpty) {
      String shown = result;
      if (_looksLikeJson(result)) {
        shown = const JsonEncoder.withIndent('  ').convert(jsonDecode(result));
      }
      kids.add(
        panel(
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 12, end: 4),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        l.t('mcpResult'),
                        style: TextStyle(
                          color: c.subtle,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                    ),
                    _IconHit(
                      icon: Icons.wrap_text,
                      label: l.t('mcpWrap'),
                      color: _wrap ? c.foreground : c.subtle,
                      onTap: () {
                        setState(() => _wrap = !_wrap);
                        _memo?.write('wrap', _wrap);
                      },
                    ),
                    _IconHit(
                      icon: _copied ? Icons.check : Icons.copy,
                      label: l.t('mcpCopy'),
                      color: c.subtle,
                      onTap: () async {
                        await Clipboard.setData(ClipboardData(text: result));
                        if (mounted) setState(() => _copied = true);
                      },
                    ),
                  ],
                ),
              ),
              ConstrainedBox(
                constraints: const BoxConstraints(maxHeight: 288),
                child: SingleChildScrollView(
                  child: SingleChildScrollView(
                    scrollDirection: _wrap ? Axis.vertical : Axis.horizontal,
                    padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
                    child: Directionality(
                      textDirection: TextDirection.ltr,
                      child: SelectableText(shown, style: mono(c.foreground)),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    } else {
      kids.add(Text(spec.statusLabel, style: TextStyle(color: c.subtle)));
    }
    if (hasDetails) {
      kids.add(
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              button: true,
              expanded: _details,
              child: InkWell(
                borderRadius: BorderRadius.circular(12),
                onTap: () {
                  setState(() => _details = !_details);
                  _memo?.write('details', _details);
                },
                child: ConstrainedBox(
                  constraints: const BoxConstraints(minHeight: 44),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      // Same rule as the row header: the closed chevron points
                      // along the reading direction, and Icon mirrors chevron_right
                      // on its own in a right-to-left layout. chevron_left also
                      // carries matchTextDirection, so picking it for Arabic drew a
                      // chevron pointing right - a hand-picked mirror on an icon
                      // that already mirrors.
                      Icon(
                        _details ? Icons.expand_more : Icons.chevron_right,
                        key: const ValueKey('mcp-details-chevron'),
                        size: 14,
                        color: c.subtlest,
                      ),
                      const SizedBox(width: 4),
                      Text(
                        l.t('mcpDetails'),
                        style: TextStyle(color: c.subtlest),
                      ),
                    ],
                  ),
                ),
              ),
            ),
            if (_details)
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (desc != null && desc.isNotEmpty) ...[
                      heading(l.t('mcpDesc'), c.subtlest),
                      const SizedBox(height: 6),
                      Text(desc, style: TextStyle(color: c.subtle)),
                      const SizedBox(height: 12),
                    ],
                    if (params != null) ...[
                      heading(l.t('mcpParams'), c.subtlest),
                      const SizedBox(height: 6),
                      panel(
                        ConstrainedBox(
                          constraints: const BoxConstraints(
                            maxHeight: 288,
                            minWidth: double.infinity,
                          ),
                          child: SingleChildScrollView(
                            padding: const EdgeInsets.all(12),
                            child: Directionality(
                              textDirection: TextDirection.ltr,
                              child: SelectableText(
                                const JsonEncoder.withIndent('  ')
                                    .convert(params),
                                style: mono(c.foreground),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
          ],
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < kids.length; i++) ...[
            if (i > 0) const SizedBox(height: 12),
            kids[i],
          ],
        ],
      ),
    );
  }
}

class _IconHit extends StatelessWidget {
  final IconData icon;
  final String label;
  final Color color;
  final VoidCallback onTap;
  const _IconHit({
    required this.icon,
    required this.label,
    required this.color,
    required this.onTap,
  });
  @override
  Widget build(BuildContext context) => Semantics(
        button: true,
        label: label,
        child: InkResponse(
          onTap: onTap,
          radius: 22,
          child: Tooltip(
            message: label,
            child: SizedBox(
              width: 44,
              height: 44,
              child: Icon(icon, size: 14, color: color),
            ),
          ),
        ),
      );
}

/// Exposed for tests: the css keyframe position curve.
class ShimmerMaskProbe {
  static double position(double t) => _ShimmerMaskState.positionAt(t);
}

class _CuaSections extends StatefulWidget {
  final List<List<String>> sections;
  const _CuaSections({required this.sections});
  @override
  State<_CuaSections> createState() => _CuaSectionsState();
}

/// A resolved screenshot provider for one section index, so a rebuild of the
/// card never re-decodes a payload. See [CuaImageCache].
class _CuaImageRef {
  _CuaImageRef(this.payload, this.provider);
  final String payload;
  final ImageProvider provider;
}

class _CuaSectionsState extends State<_CuaSections> {
  final Map<int, _CuaImageRef> _images = <int, _CuaImageRef>{};
  int _width = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final w = _targetWidth(context);
    if (w != _width) {
      _width = w;
      _images.clear();
    }
  }

  @override
  void didUpdateWidget(covariant _CuaSections old) {
    super.didUpdateWidget(old);
    final n = widget.sections.length;
    _images.removeWhere((k, _) => k >= n);
  }

  /// Decode width in physical pixels. One screen width covers a card that
  /// never spans the screen, and it stops a 10+ MP screenshot from being
  /// decoded at source resolution.
  static int _targetWidth(BuildContext context) {
    final mq = MediaQuery.maybeOf(context);
    if (mq == null) return 1080;
    return (mq.size.width * mq.devicePixelRatio).round().clamp(
          1,
          CuaImageCache.maxCacheWidth,
        );
  }

  ImageProvider _provider(int index, String payload) {
    final ref = _images[index];
    if (ref != null &&
        (identical(ref.payload, payload) || ref.payload == payload)) {
      return ref.provider;
    }
    final provider = CuaImageCache.provider(
      payload,
      _width == 0 ? 1080 : _width,
    );
    _images[index] = _CuaImageRef(payload, provider);
    return provider;
  }

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final sections = widget.sections;
    TextStyle mono(Color col, double sz) => TextStyle(
          color: col,
          fontSize: sz,
          fontFamily: ReevTypography.monoFamily,
          package: 'reev_design',
          fontFamilyFallback: ReevTypography.monoFallback,
        );
    Widget body(List<String> s, int index) {
      final lines = s[1].split('\n');
      switch (s[2]) {
        case 'kv':
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final ln in lines)
                Builder(
                  builder: (_) {
                    final p = ln.split('\u0001');
                    final ok = p.length > 3 ? p[3] : '';
                    return Padding(
                      padding: const EdgeInsets.only(bottom: 6),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          SizedBox(
                            width: 96,
                            child: Text(
                              p[0],
                              style: TextStyle(color: c.subtlest, fontSize: 13),
                            ),
                          ),
                          const SizedBox(width: 12),
                          if (ok.isNotEmpty) ...[
                            Icon(
                              ok == '+'
                                  ? Icons.check_circle_outline
                                  : Icons.cancel_outlined,
                              size: 14,
                              color: ok == '+' ? c.success : c.destructive,
                            ),
                            const SizedBox(width: 6),
                          ],
                          Expanded(
                            child: Text(
                              p.length > 1 ? p[1] : '',
                              textDirection: p.length > 2 && p[2] == 'c'
                                  ? TextDirection.ltr
                                  : null,
                              style: p.length > 2 && p[2] == 'c'
                                  ? mono(c.foreground, 13)
                                  : TextStyle(
                                      color: c.foreground,
                                      fontSize: 13,
                                    ),
                            ),
                          ),
                        ],
                      ),
                    );
                  },
                ),
            ],
          );
        case 'result':
          final p = s[1].split('\u0001');
          final ok = p[0] == 'ok';
          final col = ok ? c.foreground : c.destructive;
          return Row(
            children: [
              Icon(
                ok ? Icons.check_circle_outline : Icons.cancel_outlined,
                size: 14,
                color: col,
              ),
              const SizedBox(width: 8),
              Expanded(
                child: Text(p[1], style: TextStyle(color: col, fontSize: 13)),
              ),
            ],
          );
        case 'list':
          return ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 256),
            child: SingleChildScrollView(
              child: Column(
                children: [
                  for (final ln in lines)
                    Builder(
                      builder: (_) {
                        final p = ln.split('\u0001');
                        return Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 8,
                            vertical: 6,
                          ),
                          child: Row(
                            children: [
                              Icon(Icons.web_asset, size: 16, color: c.subtle),
                              const SizedBox(width: 8),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      p[0],
                                      style: TextStyle(
                                        color: c.foreground,
                                        fontSize: 13,
                                      ),
                                    ),
                                    if (p.length > 1 && p[1].isNotEmpty)
                                      Text(
                                        p[1],
                                        style: TextStyle(
                                          color: c.subtle,
                                          fontSize: 13,
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                              if (p.length > 2 && p[2].isNotEmpty)
                                Text(
                                  p[2],
                                  textDirection: TextDirection.ltr,
                                  style: mono(c.subtle, 13),
                                ),
                            ],
                          ),
                        );
                      },
                    ),
                ],
              ),
            ),
          );
        case 'image':
          return ClipRRect(
            borderRadius: BorderRadius.circular(8),
            child: Image(
              image: _provider(index, s[1]),
              fit: BoxFit.contain,
              errorBuilder: (_, __, ___) =>
                  Text('\u2014', style: TextStyle(color: c.subtle)),
            ),
          );
        default:
          return Text(
            s[1],
            style: TextStyle(color: c.foreground, fontSize: 13, height: 1.4),
          );
      }
    }

    final kids = <Widget>[];
    for (var i = 0; i < sections.length; i++) {
      final s = sections[i];
      if (i > 0) {
        kids.add(Divider(height: 25, thickness: 1, color: c.border));
      }
      kids.add(
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (s[0].isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Text(
                  s[0],
                  style: TextStyle(color: c.subtle, fontSize: 13),
                ),
              ),
            body(s, i),
          ],
        ),
      );
    }
    return _TreeIndent(
      child: Container(
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          color: c.panel,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: c.border),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: kids,
        ),
      ),
    );
  }
}
