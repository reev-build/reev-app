import 'package:flutter/services.dart' show KeyUpEvent, LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';

import '../tokens/reev_layout.dart';
import '../tokens/reev_motion.dart';
import '../theme/reev_theme.dart';
import '../tokens/reev_bidi_text.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_button.dart';
import 'reev_focus.dart';
import 'reev_motion_widgets.dart';

/// Longest note the permission dock accepts in its free-text row. The
/// reference allows 4096 here (PermissionDialog.tsx:1220,
/// MAX_PERMISSION_FEEDBACK_CHARS in @zcode/shared/zcode-protocol-v4,
/// snapshot.ts:257). We hold 1000 on purpose: a note that fits five lines on a
/// phone is a note, and 4096 characters is a document. A registered deviation,
/// not an unmeasured guess - both numbers are known.
const int kPermissionNoteMaxChars = 1000;

/// Lines the note field grows to before it scrolls inside itself (the
/// reference's max-h-[5lh], PermissionDialog.tsx:1247).
const int kPermissionNoteVisibleLines = 5;

/// How risky the requested action is. Drives the accent colour and icon.
enum ReevApprovalRisk { low, medium, high }

Color _riskColor(BuildContext context, ReevApprovalRisk r) {
  final c = context.colors;
  return switch (r) {
    ReevApprovalRisk.low => c.iconBlue,
    ReevApprovalRisk.medium => reevLegibleOn(
      c.warning,
      c.popover,
      c.foreground,
      min: 3.0,
    ),
    ReevApprovalRisk.high => c.destructive,
  };
}

IconData _riskIcon(ReevApprovalRisk r) => switch (r) {
  ReevApprovalRisk.low => Icons.shield_outlined,
  ReevApprovalRisk.medium => Icons.warning_amber_rounded,
  ReevApprovalRisk.high => Icons.gpp_maybe_outlined,
};

/// Permission / approval dock. A raised card with a risk accent rail, an icon
/// tile, the tool title and a risk badge, an optional command block (always
/// left-to-right, selectable text), meta chips, and a clear action row:
/// primary "Allow", secondary "Deny", and an optional low-emphasis "Always
/// allow". Buttons stack full width when the dock is narrow.
class ReevApprovalDock extends StatelessWidget {
  const ReevApprovalDock({
    super.key,
    required this.title,
    required this.riskLabel,
    required this.allowLabel,
    required this.denyLabel,
    this.risk = ReevApprovalRisk.medium,
    this.description,
    this.command,
    this.meta = const [],
    this.alwaysLabel,
    this.pendingLabel,
    this.onAllow,
    this.onDeny,
    this.onAlways,
    this.extraOptions = const [],
    this.numberedOptions,
    this.confirmLabel,
    this.onConfirm,
    this.freeTextHint,
    this.freeTextSendLabel,
    this.onFreeText,
    this.noteFocusNode,
    this.onNoteChanged,
    this.pinActions = false,
    this.keyboardHint,
    this.originLabel,
  });
  final String title;
  final String riskLabel;
  final String allowLabel;
  final String denyLabel;
  final ReevApprovalRisk risk;
  final String? description;
  final String? command;

  /// Small facts such as the working directory or the tool name.
  final List<ReevApprovalMeta> meta;
  final String? alwaysLabel;
  final String? pendingLabel;
  final VoidCallback? onAllow;
  final VoidCallback? onDeny;
  final VoidCallback? onAlways;

  /// More choices under the main buttons (Always allow, Full access, ...).
  final List<ReevApprovalOption> extraOptions;

  /// Reference layout (PermissionDialog): every permission option is a
  /// numbered, full-width row - "1. Allow / 2. Always allow / 3. Deny" - with
  /// its description inline. When this is given it replaces the
  /// Allow/Deny/Always button row and [extraOptions] entirely.
  ///
  /// A row's [ReevApprovalOption.selected] is drawn as the picked row, and
  /// [confirmLabel] + [onConfirm] add the reference's Confirm button under
  /// them: the reference answers on a second tap of the picked row or on
  /// Confirm, never on the first tap (PermissionDialog.tsx:1047-1051,
  /// :1272-1285).
  final List<ReevApprovalOption>? numberedOptions;
  final String? confirmLabel;
  final VoidCallback? onConfirm;

  /// Free-text slot ("tell the model what to do instead"). Shown when
  /// [onFreeText] and [freeTextHint] are set.
  final String? freeTextHint;
  final String? freeTextSendLabel;
  final ValueChanged<String>? onFreeText;

  /// Focus target for the free-text note. The host owns it so it can move
  /// focus onto the field when the note is the row the user picked; without
  /// it the field is reachable only by tapping.
  final FocusNode? noteFocusNode;

  /// The note as it is typed. The host needs it because a note is not always
  /// an answer of its own: the reference types the reason into the picked
  /// deny row and sends the two together, so Confirm has to carry it.
  final ValueChanged<String>? onNoteChanged;

  /// Keep the option rows and Confirm pinned while the content above them
  /// scrolls, the way the reference's bounded permission dialog does
  /// (PermissionDialog.tsx:898, options pinned at :965). The caller must give
  /// the dock a bounded height.
  final bool pinActions;

  /// The reference's chat.permission.keyboardHint (PermissionDialog.tsx:1268),
  /// shown beside Confirm: arrows choose, Enter confirms.
  final String? keyboardHint;

  /// Names who raised the request when it is not the session in view (the
  /// reference's InteractionRequestOriginBadge): one subtle line under the
  /// title, wrapping rather than truncating a long subagent name.
  final String? originLabel;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final accent = _riskColor(context, risk);
    final r = context.shape.x2lRadius;
    return Semantics(
      container: true,
      liveRegion: true,
      label: '${stripBidiControls(title)}, ${stripBidiControls(riskLabel)}',
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.popover,
          borderRadius: r,
          border: Border.all(color: c.popoverBorder),
          boxShadow: [
            BoxShadow(
              color: const Color(0xFF000000).withValues(alpha: 0.28),
              blurRadius: 24,
              offset: const Offset(0, 8),
            ),
          ],
        ),
        child: ClipRRect(
          borderRadius: r,
          child: Stack(
            children: [
              PositionedDirectional(
                start: 0,
                top: 0,
                bottom: 0,
                width: 3,
                child: ColoredBox(color: accent),
              ),
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(16, 12, 12, 12),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    // The reference pins the option rows and Confirm and lets
                    // only the content above them scroll (PermissionDialog.tsx:898
                    // max-h + [@media(min-height:36rem)]:overflow-hidden, options
                    // pinned at :965 shrink-0). With everything in one scroll a long
                    // command pushed Allow and Deny out of reach.
                    if (pinActions)
                      Flexible(
                        child: SingleChildScrollView(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Row(
                                crossAxisAlignment: CrossAxisAlignment.center,
                                children: [
                                  Container(
                                    width: 28,
                                    height: 28,
                                    decoration: BoxDecoration(
                                      color: accent.withValues(alpha: 0.14),
                                      borderRadius: context.shape.mdRadius,
                                    ),
                                    child: Icon(
                                      _riskIcon(risk),
                                      size: 16,
                                      color: reevLegibleOn(
                                        accent,
                                        c.popover,
                                        c.foreground,
                                        min: 3,
                                      ),
                                    ),
                                  ),
                                  const SizedBox(width: ReevSpacing.s3),
                                  Expanded(
                                    child: BidiText(
                                      title,
                                      maxLines: 2,
                                      overflow: TextOverflow.ellipsis,
                                      style: t.base.copyWith(
                                        color: c.popoverForeground,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                  ),
                                  const SizedBox(width: ReevSpacing.s2),
                                  _RiskBadge(
                                    label: riskLabel,
                                    color: accent,
                                    textColor: reevLegibleOn(
                                      accent,
                                      c.popover,
                                      c.foreground,
                                    ),
                                  ),
                                ],
                              ),
                              if (originLabel != null) ...[
                                const SizedBox(height: ReevSpacing.s1),
                                BidiText(
                                  originLabel!,
                                  style: t.sm.copyWith(
                                    color: c.foregroundSubtle,
                                  ),
                                ),
                              ],
                              if (description != null) ...[
                                const SizedBox(height: ReevSpacing.s2),
                                BidiText(
                                  description!,
                                  style: t.sm.copyWith(
                                    color: reevLegibleText(
                                      c.foregroundSubtle,
                                      c.background,
                                      c.foreground,
                                    ),
                                  ),
                                ),
                              ],
                              if (command != null) ...[
                                const SizedBox(height: ReevSpacing.s3),
                                _CommandBlock(command: command!),
                              ],
                              if (meta.isNotEmpty) ...[
                                const SizedBox(height: ReevSpacing.s3),
                                Wrap(
                                  spacing: ReevSpacing.s2,
                                  runSpacing: ReevSpacing.s2,
                                  children: [
                                    for (final m in meta) _MetaChip(m),
                                  ],
                                ),
                              ],
                            ],
                          ),
                        ),
                      )
                    else ...[
                      Row(
                        crossAxisAlignment: CrossAxisAlignment.center,
                        children: [
                          Container(
                            width: 28,
                            height: 28,
                            decoration: BoxDecoration(
                              color: accent.withValues(alpha: 0.14),
                              borderRadius: context.shape.mdRadius,
                            ),
                            child: Icon(
                              _riskIcon(risk),
                              size: 16,
                              color: reevLegibleOn(
                                accent,
                                c.popover,
                                c.foreground,
                                min: 3,
                              ),
                            ),
                          ),
                          const SizedBox(width: ReevSpacing.s3),
                          Expanded(
                            child: BidiText(
                              title,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: t.base.copyWith(
                                color: c.popoverForeground,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                          const SizedBox(width: ReevSpacing.s2),
                          _RiskBadge(
                            label: riskLabel,
                            color: accent,
                            textColor: reevLegibleOn(
                              accent,
                              c.popover,
                              c.foreground,
                            ),
                          ),
                        ],
                      ),
                      if (description != null) ...[
                        const SizedBox(height: ReevSpacing.s2),
                        BidiText(
                          description!,
                          style: t.sm.copyWith(
                            color: reevLegibleText(
                              c.foregroundSubtle,
                              c.background,
                              c.foreground,
                            ),
                          ),
                        ),
                      ],
                      if (command != null) ...[
                        const SizedBox(height: ReevSpacing.s3),
                        _CommandBlock(command: command!),
                      ],
                      if (meta.isNotEmpty) ...[
                        const SizedBox(height: ReevSpacing.s3),
                        Wrap(
                          spacing: ReevSpacing.s2,
                          runSpacing: ReevSpacing.s2,
                          children: [for (final m in meta) _MetaChip(m)],
                        ),
                      ],
                    ],
                    const SizedBox(height: ReevSpacing.s3),
                    if (numberedOptions != null) ...[
                      for (var i = 0; i < numberedOptions!.length; i++)
                        _NumberedOption(
                          index: i + 1,
                          option: numberedOptions![i],
                        ),
                      if (onConfirm != null && confirmLabel != null)
                        Padding(
                          padding: const EdgeInsetsDirectional.only(
                            top: ReevSpacing.s2,
                          ),
                          child: ReevButton(
                            key: const Key('approval-confirm'),
                            label: confirmLabel!,
                            variant: ReevButtonVariant.primary,
                            size: ReevButtonSize.compact,
                            expand: true,
                            onPressed: () {
                              ReevHaptics.fire(ReevHapticKind.medium);
                              onConfirm!();
                            },
                          ),
                        ),
                    ] else ...[
                      _Actions(
                        allowLabel: allowLabel,
                        denyLabel: denyLabel,
                        alwaysLabel: alwaysLabel,
                        pendingLabel: pendingLabel,
                        destructive: risk == ReevApprovalRisk.high,
                        onAllow: onAllow,
                        onDeny: onDeny,
                        onAlways: onAlways,
                      ),
                      for (final o in extraOptions) ...[
                        const SizedBox(height: ReevSpacing.s1),
                        _ExtraOption(o),
                      ],
                    ],
                    if (keyboardHint != null) ...[
                      const SizedBox(height: ReevSpacing.s2),
                      Row(
                        children: [
                          Icon(
                            Icons.info_outline,
                            size: 14,
                            color: c.foregroundSubtle,
                          ),
                          const SizedBox(width: 4),
                          Expanded(
                            child: BidiText(
                              keyboardHint!,
                              style: t.x2s.copyWith(color: c.foregroundSubtle),
                            ),
                          ),
                        ],
                      ),
                    ],
                    if (onFreeText != null && freeTextHint != null) ...[
                      const SizedBox(height: ReevSpacing.s2),
                      _FreeText(
                        hint: freeTextHint!,
                        sendLabel: freeTextSendLabel ?? '',
                        onSend: onFreeText!,
                        focusNode: noteFocusNode,
                        onChanged: onNoteChanged,
                      ),
                    ],
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class ReevApprovalMeta {
  const ReevApprovalMeta(this.label, {this.icon});
  final String label;
  final IconData? icon;
}

class _RiskBadge extends StatelessWidget {
  const _RiskBadge({
    required this.label,
    required this.color,
    required this.textColor,
  });
  final String label;
  final Color color;
  final Color textColor;
  @override
  Widget build(BuildContext context) {
    final t = context.typography;
    return Container(
      padding: const EdgeInsetsDirectional.fromSTEB(8, 2, 8, 2),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.14),
        borderRadius: context.shape.fullRadius,
      ),
      child: BidiText(
        label,
        maxLines: 1,
        style: t.xs.copyWith(color: textColor, fontWeight: FontWeight.w600),
      ),
    );
  }
}

class _CommandBlock extends StatelessWidget {
  const _CommandBlock({required this.command});
  final String command;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Container(
      width: double.infinity,
      padding: const EdgeInsetsDirectional.fromSTEB(12, 10, 12, 10),
      decoration: BoxDecoration(
        color: c.background,
        borderRadius: context.shape.lgRadius,
        border: Border.all(color: c.border),
      ),
      // Commands are code: always left-to-right, start-aligned to the UI.
      child: Directionality(
        textDirection: TextDirection.ltr,
        child: Align(
          alignment: AlignmentDirectional.centerStart,
          child: Text.rich(
            TextSpan(
              children: [
                TextSpan(
                  text: r'$ ',
                  style: t.monoBase.copyWith(
                    color: reevLegibleText(
                      c.foregroundSubtlest,
                      c.background,
                      c.foreground,
                    ),
                  ),
                ),
                TextSpan(
                  text: command,
                  style: t.monoBase.copyWith(color: c.foreground),
                ),
              ],
            ),
            maxLines: 4,
            overflow: TextOverflow.ellipsis,
          ),
        ),
      ),
    );
  }
}

class _MetaChip extends StatelessWidget {
  const _MetaChip(this.m);
  final ReevApprovalMeta m;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    return Container(
      padding: const EdgeInsetsDirectional.fromSTEB(8, 4, 10, 4),
      decoration: BoxDecoration(
        color: c.tag,
        borderRadius: context.shape.fullRadius,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (m.icon != null) ...[
            Icon(m.icon, size: 14, color: c.foregroundSubtle),
            const SizedBox(width: 4),
          ],
          Flexible(
            child: BidiText(
              m.label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: t.xs.copyWith(
                color: reevLegibleText(
                  c.foregroundSubtle,
                  c.background,
                  c.foreground,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// One numbered permission option, the reference's list row: number, label,
/// optional inline description, full width, reject rows styled as a rejection.
class _NumberedOption extends StatelessWidget {
  const _NumberedOption({required this.index, required this.option});
  final int index;
  final ReevApprovalOption option;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final enabled = option.onTap != null;
    return Opacity(
      opacity: enabled ? 1 : 0.5,
      child: Semantics(
        button: true,
        enabled: enabled,
        selected: option.selected,
        child: InkWell(
          key: ValueKey('approval-option-$index'),
          focusNode: option.focusNode,
          // Programmatic focus (a permission opening, a row being picked) is
          // for the screen reader, not for the eye: the reference has no focus
          // ring on these rows either.
          focusColor: Colors.transparent,
          onTap: option.onTap == null
              ? null
              : () {
                  ReevHaptics.fire(ReevHapticKind.medium);
                  option.onTap!();
                },
          borderRadius: context.shape.lgRadius,
          child: DecoratedBox(
            decoration: option.selected
                ? BoxDecoration(
                    color: c.foreground.withValues(alpha: 0.07),
                    borderRadius: context.shape.lgRadius,
                    border: Border.all(
                      color: c.foreground.withValues(alpha: 0.18),
                    ),
                  )
                : const BoxDecoration(),
            child: Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s2,
                vertical: ReevSpacing.s2,
              ),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    width: 20,
                    child: Text(
                      '$index.',
                      style: t.base.copyWith(
                        color: c.foregroundSubtlest,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                  const SizedBox(width: ReevSpacing.s2),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Wrap(
                          crossAxisAlignment: WrapCrossAlignment.center,
                          spacing: ReevSpacing.s3,
                          runSpacing: 2,
                          children: [
                            // Reference (PermissionDialog): every option row
                            // draws its label in the normal foreground, a
                            // rejection included; the only emphasis a row gets
                            // is its background (the theme's hover wash on
                            // press, reev_theme.dart). Painting Deny in the
                            // destructive colour made the last row read as an
                            // error and pulled it away from the two grants
                            // above it.
                            Text(
                              option.label,
                              style: t.base.copyWith(
                                color: c.foreground,
                                fontWeight: FontWeight.w500,
                              ),
                            ),
                            if (option.tag != null)
                              Text(
                                option.tag!,
                                style: t.sm.copyWith(color: c.foregroundSubtle),
                              ),
                          ],
                        ),
                        if (option.description != null)
                          Padding(
                            padding: const EdgeInsetsDirectional.only(top: 2),
                            child: Text(
                              option.description!,
                              style: t.sm.copyWith(color: c.foregroundSubtle),
                            ),
                          ),
                      ],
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

class _Actions extends StatelessWidget {
  const _Actions({
    required this.allowLabel,
    required this.denyLabel,
    required this.destructive,
    this.alwaysLabel,
    this.pendingLabel,
    this.onAllow,
    this.onDeny,
    this.onAlways,
  });
  final String allowLabel;
  final String denyLabel;
  final String? alwaysLabel;
  final String? pendingLabel;
  final bool destructive;
  final VoidCallback? onAllow;
  final VoidCallback? onDeny;
  final VoidCallback? onAlways;

  /// Allow / Deny / Always are confirmed decisions: medium thump.
  static VoidCallback? _confirm(VoidCallback? f) => f == null
      ? null
      : () {
          ReevHaptics.fire(ReevHapticKind.medium);
          f();
        };

  @override
  Widget build(BuildContext context) {
    const size = ReevButtonSize.compact;
    final deny = ReevButton(
      label: denyLabel,
      variant: ReevButtonVariant.secondary,
      size: size,
      expand: true,
      onPressed: _confirm(onDeny),
    );
    final always = alwaysLabel == null
        ? null
        : ReevButton(
            label: alwaysLabel!,
            variant: ReevButtonVariant.ghost,
            size: size,
            expand: true,
            onPressed: _confirm(onAlways),
          );
    final allow = ReevButton(
      label: pendingLabel ?? allowLabel,
      variant: ReevButtonVariant.primary,
      size: size,
      expand: true,
      onPressed: pendingLabel == null ? _confirm(onAllow) : null,
    );
    // One row: Deny, (Always), Allow. Allow is the only filled button.
    // Slots are sized from the label widths so every label shows in full when
    // the row has room: short labels get less, long ones get more.
    final style = context.typography.caption;
    final dir = Directionality.of(context);
    double need(String l) {
      final tp = TextPainter(
        text: TextSpan(text: l, style: style),
        textDirection: dir,
        maxLines: 1,
      )..layout();
      // Button horizontal padding (2 x s3) plus a little slack.
      return tp.width + 2 * ReevSpacing.s3 + 6;
    }

    int flexFor(String l) => need(l).ceil();
    return Row(
      children: [
        Expanded(flex: flexFor(denyLabel), child: deny),
        if (always != null) ...[
          const SizedBox(width: ReevSpacing.s2),
          Expanded(flex: flexFor(alwaysLabel!), child: always),
        ],
        const SizedBox(width: ReevSpacing.s2),
        Expanded(flex: flexFor(pendingLabel ?? allowLabel), child: allow),
      ],
    );
  }
}

// ---------------------------------------------------------------------------
// Ask-user question panel
// ---------------------------------------------------------------------------

class ReevQuestionOption {
  const ReevQuestionOption({
    required this.id,
    required this.label,
    this.description,
    this.recommended = false,
  });
  final String id;
  final String label;
  final String? description;
  final bool recommended;
}

/// One question: single choice, multi choice, optional free-text "Other".
class ReevQuestionData {
  const ReevQuestionData({
    required this.header,
    required this.question,
    required this.options,
    this.multiSelect = false,
    this.allowOther = true,
  });
  final String header;
  final String question;
  final List<ReevQuestionOption> options;
  final bool multiSelect;
  final bool allowOther;
}

/// Answer to one question: chosen option ids and optional free text.
class ReevQuestionAnswer {
  const ReevQuestionAnswer({this.selected = const {}, this.other = ''});
  final Set<String> selected;
  final String other;
  bool get isEmpty => selected.isEmpty && other.trim().isEmpty;
}

class ReevQuestionLabels {
  const ReevQuestionLabels({
    required this.stepOf,
    required this.next,
    required this.back,
    required this.submit,
    required this.skip,
    required this.dismiss,
    required this.otherLabel,
    required this.otherHint,
    required this.multiHint,
    required this.recommended,
    required this.expandQuestion,
    required this.collapseQuestion,
  });

  /// Called with (current, total), e.g. "Question 1 of 3".
  final String Function(int current, int total) stepOf;
  final String next;
  final String back;
  final String submit;
  final String skip;

  /// The reference's chat.elicitation.dismiss: leaves the whole questionnaire
  /// from any question, in one tap.
  final String dismiss;
  final String otherLabel;
  final String otherHint;
  final String multiHint;
  final String recommended;

  /// The long-question toggle's two labels: chat.elicitation.expandQuestion and
  /// chat.elicitation.collapseQuestion in the reference (ElicitationDialog.tsx:
  /// 935-939 @82a618d4), each its own string rather than a generic more/less.
  final String expandQuestion;
  final String collapseQuestion;
}

/// Ask-user question screen: segmented progress, step label, question, option
/// cards (radio or check indicator, title, description, "recommended" tag), an
/// "Other" card that reveals a free-text field, and a footer with Back, Skip
/// and Next/Submit. Works for one or many questions.
class ReevQuestionPanel extends StatefulWidget {
  const ReevQuestionPanel({
    super.key,
    required this.questions,
    required this.labels,
    required this.onSubmit,
    this.onSkip,
    this.onDismiss,
    this.initialIndex = 0,
    this.initialAnswers,
  });
  final List<ReevQuestionData> questions;
  final ReevQuestionLabels labels;
  final ValueChanged<List<ReevQuestionAnswer>> onSubmit;
  final VoidCallback? onSkip;

  /// Decline the request itself (the wire's "decline"), as opposed to
  /// [onSubmit] with nothing answered, which is still an accept.
  final VoidCallback? onDismiss;
  final int initialIndex;
  final List<ReevQuestionAnswer>? initialAnswers;

  @override
  State<ReevQuestionPanel> createState() => _ReevQuestionPanelState();
}

class _ReevQuestionPanelState extends State<ReevQuestionPanel> {
  late int _i = widget.initialIndex;
  late final List<Set<String>> _sel = [
    for (var k = 0; k < widget.questions.length; k++)
      {...?widget.initialAnswers?[k].selected},
  ];
  late final List<TextEditingController> _other = [
    for (var k = 0; k < widget.questions.length; k++)
      TextEditingController(text: widget.initialAnswers?[k].other ?? ''),
  ];
  late final List<bool> _otherOn = [
    for (var k = 0; k < widget.questions.length; k++)
      (widget.initialAnswers?[k].other ?? '').isNotEmpty,
  ];

  @override
  void dispose() {
    for (final c in _other) {
      c.dispose();
    }
    for (final n in _nodes) {
      n.dispose();
    }
    _scope.dispose();
    super.dispose();
  }

  ReevQuestionAnswer _answer(int k) => ReevQuestionAnswer(
    selected: _sel[k],
    other: _otherOn[k] ? _other[k].text : '',
  );

  bool get _last => _i == widget.questions.length - 1;

  /// The row the keyboard is on. The rows toggle the answer directly, so the
  /// arrows need a cursor of their own; the permission dock's `_picked` does
  /// the same job there (permission_dock.dart:88-131).
  int _cursor = -1;

  /// Whether the long question is opened out. The reference resets it whenever
  /// the question changes (ElicitationDialog.tsx:398 @82a618d4).
  bool _qExpanded = false;

  /// One node per row of the current question. The reference moves real focus
  /// between the option buttons (optionRefs + optionRefs.current[i].focus(),
  /// ElicitationDialog.tsx:408-419 @82a618d4); the ring the user sees is that
  /// focus, not a painted highlight of ours.
  final List<FocusNode> _nodes = <FocusNode>[];

  /// The panel's own scope. The reference focuses the card container whenever
  /// nothing is active (ElicitationDialog.tsx:421-430 @82a618d4), so the keys
  /// arrive even after a question change has cleared the cursor.
  final FocusScopeNode _scope = FocusScopeNode(debugLabel: 'question-panel');

  FocusNode _nodeFor(int i) {
    while (_nodes.length <= i) {
      _nodes.add(FocusNode(debugLabel: 'question-row-${_nodes.length}'));
    }
    return _nodes[i];
  }

  void _focusRow(int i) {
    if (i < 0) return;
    setState(() => _cursor = i);
    _nodeFor(i).requestFocus();
  }


  /// Rows the arrows walk: the options, plus the Other card when it is offered.
  int get _rowCount =>
      widget.questions[_i].options.length +
      (widget.questions[_i].allowOther ? 1 : 0);

  /// True while a text field has the keyboard (the Other box): arrows and Space
  /// belong to the caret then. Same check as the dock's (_noteOwnsKeyboard).
  bool _fieldOwnsKeyboard() {
    final f = FocusManager.instance.primaryFocus;
    if (f == null) return false;
    if (f.debugLabel == 'EditableText') return true;
    return f.context?.findAncestorWidgetOfExactType<EditableText>() != null;
  }

  /// Next / Submit, shared by the button and Enter.
  /// Where the cursor lands when the question changes. The reference re-seeds
  /// it to the row the new question already has an answer on, and to nothing
  /// when it has none - `getPreferredActiveOptionIndex` in advanceFromQuestion
  /// (ElicitationDialog.tsx:464-475 @82a618d4) and in goBack (:512-521). Only
  /// plan approval forces the first row. Landing on row 0 unconditionally drew
  /// a ring the reference does not draw, and moved six pane goldens (row 108).
  int _preferredCursor(int qi) {
    final q = widget.questions[qi];
    final sel = _sel[qi];
    for (var i = 0; i < q.options.length; i++) {
      if (sel.contains(q.options[i].id)) return i;
    }
    if (q.allowOther && _otherOn[qi]) return q.options.length;
    return -1;
  }

  /// Put the keyboard where the cursor is: the row when there is one, the panel
  /// itself when there is not.
  void _seedFocus() {
    if (_cursor < 0) {
      // A scope keeps its focused child, so asking the scope for focus is not
      // enough: clear the row first, then park focus on the panel itself.
      final f = FocusManager.instance.primaryFocus;
      if (f != null && f != _scope) {
        f.unfocus(disposition: UnfocusDisposition.scope);
      }
      _scope.requestFocus();
    } else {
      _nodeFor(_cursor).requestFocus();
    }
  }

  /// The reference fills in the option the user has focused but never tapped
  /// when they advance, so a question they navigated and left alone still
  /// submits a real answer; a question they never navigated at all submits
  /// nothing, which is an explicit skip (`getDraftsWithAutoSelectedOption`,
  /// ElicitationDialog.tsx:493-511, applied on advance at :544 and :575
  /// @ REEV archive 2026-12-01 (copy c7735821, 26,141 files)). It does not
  /// apply to multi-select, and it never overrides an answer the user has
  /// already given, whether that is a tapped option or a typed Other.
  void _autoSelectFocused() {
    final q = widget.questions[_i];
    if (q.multiSelect || _sel[_i].isNotEmpty) return;
    // A typed Other answer is an answer: the reference tests the draft's
    // custom answer as well as its selected values before filling.
    if (_otherOn[_i] && _other[_i].text.trim().isNotEmpty) return;
    if (_cursor < 0 || _cursor >= q.options.length) return;
    _sel[_i].add(q.options[_cursor].id);
  }

  void _advance() {
    _autoSelectFocused();
    if (_last) {
      widget.onSubmit([
        for (var k = 0; k < widget.questions.length; k++) _answer(k),
      ]);
    } else {
      setState(() {
        _i++;
        _cursor = _preferredCursor(_i);
        _qExpanded = false;
      });
      _seedFocus();
    }
  }

  void _back() {
    if (_i == 0) return;
    setState(() {
      _i--;
      _cursor = _preferredCursor(_i);
      _qExpanded = false;
    });
    _seedFocus();
  }

  /// The reference's questionnaire keys (ElicitationDialog.tsx:605-660):
  /// arrows move the highlight, Space toggles the row under it, Enter advances
  /// and submits on the last question, Escape goes back and dismisses on the
  /// first. The guards match the permission dock's (permission_dock.dart:95-131).
  KeyEventResult _onKey(KeyEvent ev) {
    if (ev is KeyUpEvent) return KeyEventResult.ignored;
    if (_fieldOwnsKeyboard()) return KeyEventResult.ignored;
    final k = ev.logicalKey;
    final rows = _rowCount;
    if (k == LogicalKeyboardKey.arrowDown ||
        k == LogicalKeyboardKey.arrowRight) {
      if (rows == 0) return KeyEventResult.ignored;
      _focusRow(_cursor < 0 ? 0 : (_cursor + 1) % rows);
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.arrowUp ||
        k == LogicalKeyboardKey.arrowLeft) {
      if (rows == 0) return KeyEventResult.ignored;
      _focusRow(_cursor < 0 ? rows - 1 : (_cursor - 1 + rows) % rows);
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.space) {
      final q = widget.questions[_i];
      if (_cursor < 0) return KeyEventResult.handled;
      if (_cursor < q.options.length) {
        _toggle(q.options[_cursor]);
      } else if (q.allowOther) {
        _toggleOther();
      }
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.enter || k == LogicalKeyboardKey.numpadEnter) {
      _advance();
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.escape) {
      if (_i > 0) {
        _back();
      } else {
        widget.onDismiss?.call();
      }
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  void _toggle(ReevQuestionOption o) {
    final q = widget.questions[_i];
    setState(() {
      if (q.multiSelect) {
        _sel[_i].contains(o.id) ? _sel[_i].remove(o.id) : _sel[_i].add(o.id);
      } else {
        _sel[_i]
          ..clear()
          ..add(o.id);
        _otherOn[_i] = false;
      }
    });
  }

  void _toggleOther() {
    final q = widget.questions[_i];
    setState(() {
      if (!q.multiSelect) _sel[_i].clear();
      _otherOn[_i] = !_otherOn[_i] || !q.multiSelect ? true : false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final l = widget.labels;
    final q = widget.questions[_i];
    final total = widget.questions.length;
    // The reference offers the clamp only below the md breakpoint
    // (`max-md:line-clamp-4`), and only for a title over 80 characters or one
    // that already wraps (ElicitationDialog.tsx:934, 997-1023 @82a618d4).
    final compact = ReevLayout.isCompact(context);
    final longQuestion = q.question.length > 80 || q.question.contains('\n');
    final clampQuestion = compact && longQuestion && !_qExpanded;
    final r = context.shape.x2lRadius;
    // The panel is the focus scope, so the keys work as soon as it opens and
    // stop while the Other field holds the caret (row 108).
    // A FocusScope, not a Focus: the reference focuses its card container on
    // mount so the panel receives keys at all (ElicitationDialog.tsx:421-430
    // @82a618d4, with activeOptionIndex at -1), and a scope takes focus without
    // drawing a ring of its own.
    return FocusScope(
      node: _scope,
      autofocus: true,
      onKeyEvent: (_, ev) => _onKey(ev),
      child: Semantics(
      container: true,
      label: l.stepOf(_i + 1, total),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.popover,
          borderRadius: r,
          border: Border.all(color: c.popoverBorder),
          boxShadow: [
            BoxShadow(
              color: const Color(0xFF000000).withValues(alpha: 0.28),
              blurRadius: 24,
              offset: const Offset(0, 8),
            ),
          ],
        ),
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(16, 16, 16, 12),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              if (total > 1) ...[
                _Segments(total: total, current: _i),
                const SizedBox(height: ReevSpacing.s3),
              ],
              Row(
                children: [
                  Expanded(
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: Container(
                        padding: const EdgeInsetsDirectional.fromSTEB(
                          8,
                          2,
                          8,
                          2,
                        ),
                        decoration: BoxDecoration(
                          color: c.interactionAskSurface,
                          borderRadius: context.shape.fullRadius,
                        ),
                        child: BidiText(
                          q.header,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: t.xs.copyWith(
                            color: c.interactionAskForeground,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                    ),
                  ),
                  if (total > 1)
                    BidiText(
                      l.stepOf(_i + 1, total),
                      style: t.xs.copyWith(
                        color: reevLegibleText(
                          c.foregroundSubtle,
                          c.background,
                          c.foreground,
                        ),
                      ),
                    ),
                ],
              ),
              const SizedBox(height: ReevSpacing.s3),
              BidiText(
                q.question,
                maxLines: clampQuestion ? 4 : null,
                overflow: clampQuestion ? TextOverflow.ellipsis : null,
                style: t.lg.copyWith(
                  color: c.popoverForeground,
                  fontWeight: FontWeight.w600,
                ),
              ),
              if (compact && longQuestion) ...[
                const SizedBox(height: 2),
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: ReevButton(
                    label:
                        _qExpanded ? l.collapseQuestion : l.expandQuestion,
                    variant: ReevButtonVariant.ghost,
                    icon: Icon(
                      _qExpanded
                          ? Icons.keyboard_arrow_up
                          : Icons.keyboard_arrow_down,
                      size: 16,
                    ),
                    onPressed: () =>
                        setState(() => _qExpanded = !_qExpanded),
                  ),
                ),
              ],
              if (q.multiSelect) ...[
                const SizedBox(height: 2),
                BidiText(
                  l.multiHint,
                  style: t.sm.copyWith(
                    color: reevLegibleText(
                      c.foregroundSubtle,
                      c.background,
                      c.foreground,
                    ),
                  ),
                ),
              ],
              const SizedBox(height: ReevSpacing.s3),
              for (var oi = 0; oi < q.options.length; oi++) ...[
                _OptionCard(
                  label: q.options[oi].label,
                  description: q.options[oi].description,
                  tag: q.options[oi].recommended ? l.recommended : null,
                  multi: q.multiSelect,
                  selected: _sel[_i].contains(q.options[oi].id),
                  focused: _cursor == oi,
                  focusNode: _nodeFor(oi),
                  onTap: () => _toggle(q.options[oi]),
                ),
                const SizedBox(height: ReevSpacing.s2),
              ],
              if (q.allowOther) ...[
                _OptionCard(
                  label: l.otherLabel,
                  multi: q.multiSelect,
                  selected: _otherOn[_i],
                  focused: _cursor == q.options.length,
                  focusNode: _nodeFor(q.options.length),
                  leadingIcon: Icons.edit_outlined,
                  onTap: _toggleOther,
                ),
                ReevAnimatedSize(
                  child: _otherOn[_i]
                      ? Padding(
                          padding: const EdgeInsets.only(top: ReevSpacing.s2),
                          child: TextField(
                            controller: _other[_i],
                            autofocus: true,
                            minLines: 2,
                            maxLines: 4,
                            onChanged: (_) => setState(() {}),
                            style: t.base.copyWith(color: c.foreground),
                            decoration: InputDecoration(
                              hintText: l.otherHint,
                              hintStyle: t.base.copyWith(
                                color: reevLegibleText(
                                  c.foregroundSubtlest,
                                  c.input,
                                  c.foreground,
                                ),
                              ),
                              filled: true,
                              fillColor: c.input,
                              contentPadding: const EdgeInsetsDirectional.all(
                                12,
                              ),
                              border: OutlineInputBorder(
                                borderRadius: context.shape.lgRadius,
                                borderSide: BorderSide(color: c.inputBorder),
                              ),
                              enabledBorder: OutlineInputBorder(
                                borderRadius: context.shape.lgRadius,
                                borderSide: BorderSide(color: c.inputBorder),
                              ),
                              focusedBorder: OutlineInputBorder(
                                borderRadius: context.shape.lgRadius,
                                borderSide: BorderSide(
                                  color: c.inputBorderFocused,
                                  width: 1.5,
                                ),
                              ),
                            ),
                          ),
                        )
                      : const SizedBox(width: double.infinity),
                ),
              ],
              const SizedBox(height: ReevSpacing.s3),
              Row(
                children: [
                  if (_i > 0)
                    ReevButton(
                      label: l.back,
                      variant: ReevButtonVariant.ghost,
                      icon: const Icon(Icons.arrow_back, size: 18),
                      onPressed: _back,
                    ),
                  // The reference dismisses the whole questionnaire in one tap
                  // from ANY question (ElicitationDialog.tsx:1148-1151, dismiss()
                  // at :527-530 responding "decline"). Ours only offered Skip on
                  // the first question, so declining from question 2 meant
                  // walking Back to question 1 to reach it.
                  if (widget.onDismiss != null) ...[
                    if (_i > 0) const SizedBox(width: ReevSpacing.s2),
                    ReevButton(
                      label: l.dismiss,
                      variant: ReevButtonVariant.secondary,
                      onPressed: widget.onDismiss,
                    ),
                  ] else if (_i == 0 && widget.onSkip != null)
                    ReevButton(
                      label: l.skip,
                      variant: ReevButtonVariant.ghost,
                      onPressed: widget.onSkip,
                    ),
                  const Spacer(),
                  // AskUserQuestion is optional clarification, not a required
                  // form: the reference submits whatever the user actually
                  // provided, partial or empty, and lets the agent continue
                  // with its best judgement (ElicitationDialog.tsx:276-286,
                  // submitWithDrafts :453). The button therefore never
                  // disables on a missing selection - a disabled primary on a
                  // question the user wants to skip is a dead end, and the
                  // only other exit used to be walking Back to question 1.
                  ReevButton(
                    label: _last ? l.submit : l.next,
                    variant: ReevButtonVariant.primary,
                    onPressed: _advance,
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
      ),
    );
  }
}

class _Segments extends StatelessWidget {
  const _Segments({required this.total, required this.current});
  final int total;
  final int current;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Row(
      children: [
        for (var k = 0; k < total; k++) ...[
          if (k > 0) const SizedBox(width: 4),
          Expanded(
            child: Container(
              height: 4,
              decoration: BoxDecoration(
                color: k <= current ? c.brand : c.border,
                borderRadius: context.shape.fullRadius,
              ),
            ),
          ),
        ],
      ],
    );
  }
}

class _OptionCard extends StatelessWidget {
  const _OptionCard({
    required this.label,
    required this.multi,
    required this.selected,
    required this.onTap,
    this.description,
    this.tag,
    this.leadingIcon,
    this.focused = false,
    this.focusNode,
  });
  final String label;
  final String? description;
  final String? tag;
  final bool multi;
  final bool selected;
  final IconData? leadingIcon;

  /// Under the keyboard cursor: drawn with a heavier brand border so the user
  /// can see where Space and Enter will land (row 108).
  final bool focused;

  /// The row's own focus node: arrows move focus here, and the ring that
  /// follows is the cursor the user sees.
  final FocusNode? focusNode;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final r = context.shape.xlRadius;
    final indicator = AnimatedContainer(
      duration: context.motion.effective(ReevMotion.fastD),
      width: 22,
      height: 22,
      decoration: BoxDecoration(
        shape: multi ? BoxShape.rectangle : BoxShape.circle,
        borderRadius: multi ? BorderRadius.circular(6) : null,
        color: selected ? c.brand : const Color(0x00000000),
        border: Border.all(
          color: selected ? c.brand : c.borderHover,
          width: 1.5,
        ),
      ),
      child: selected
          ? Icon(
              multi ? Icons.check : Icons.circle,
              size: multi ? 16 : 8,
              color: c.foregroundInverse,
            )
          : null,
    );
    return Semantics(
      button: true,
      inMutuallyExclusiveGroup: !multi,
      checked: selected,
      label: stripBidiControls(label),
      excludeSemantics: true,
      onTap: onTap,
      child: ReevFocusRing(
        borderRadius: r,
        child: Material(
          color: selected ? c.cardSelected : c.card,
          shape: RoundedRectangleBorder(
            borderRadius: r,
            side: BorderSide(
              color: selected || focused ? c.brand : c.cardBorder,
              width: focused ? 2 : (selected ? 1.5 : 1),
            ),
          ),
          child: InkWell(
            borderRadius: r,
            focusNode: focusNode,
            onTap: onTap,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 52),
              child: Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(14, 10, 14, 10),
                child: Row(
                  children: [
                    if (leadingIcon != null) ...[
                      Icon(leadingIcon, size: 18, color: c.foregroundSubtle),
                      const SizedBox(width: ReevSpacing.s3),
                    ],
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Row(
                            children: [
                              Flexible(
                                child: BidiText(
                                  label,
                                  style: t.base.copyWith(
                                    color: c.foreground,
                                    fontWeight: FontWeight.w500,
                                  ),
                                ),
                              ),
                              if (tag != null) ...[
                                const SizedBox(width: ReevSpacing.s2),
                                Container(
                                  padding: const EdgeInsetsDirectional.fromSTEB(
                                    6,
                                    1,
                                    6,
                                    1,
                                  ),
                                  decoration: BoxDecoration(
                                    color: c.brand.withValues(alpha: 0.16),
                                    borderRadius: context.shape.fullRadius,
                                  ),
                                  child: BidiText(
                                    tag!,
                                    style: t.x2s.copyWith(color: c.brand),
                                  ),
                                ),
                              ],
                            ],
                          ),
                          if (description != null) ...[
                            const SizedBox(height: 2),
                            BidiText(
                              description!,
                              style: t.sm.copyWith(
                                color: reevLegibleText(
                                  c.foregroundSubtle,
                                  c.background,
                                  c.foreground,
                                ),
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(width: ReevSpacing.s3),
                    indicator,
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

// ---------------------------------------------------------------------------
// Extra options and free text for the approval dock
// ---------------------------------------------------------------------------

enum ReevApprovalOptionKind {
  /// Ordinary choice such as "Always allow".
  normal,

  /// Broad, risky grant such as "Full access". Drawn as an explicit warning
  /// tile with a tag. It is never the primary action and never pre-focused.
  elevated,
}

class ReevApprovalOption {
  const ReevApprovalOption({
    required this.label,
    this.description,
    this.tag,
    this.icon,
    this.kind = ReevApprovalOptionKind.normal,
    this.onTap,
    this.reject = false,
    this.selected = false,
    this.focusNode,
  });

  /// The row the user picked but has not answered yet: drawn with a wash and
  /// a hairline, and answered on a second tap or on Confirm.
  final bool selected;

  /// A rejection option (wire kind rejectOnce / rejectAlways): same list row,
  /// reject styling, and it is the one the reference labels Deny.
  final bool reject;
  final String label;
  final String? description;

  /// Small marker, e.g. "Not recommended".
  final String? tag;
  final IconData? icon;
  final ReevApprovalOptionKind kind;
  final VoidCallback? onTap;

  /// Where focus lands when the row is picked or when the dock opens on it, so
  /// a screen reader announces the choice rather than leaving focus behind.
  /// The row paints no focus highlight (see [_NumberedOption]): on a phone a
  /// ring around a full-width row reads as a stray box, not as focus.
  final FocusNode? focusNode;
}

class _ExtraOption extends StatelessWidget {
  const _ExtraOption(this.o);
  final ReevApprovalOption o;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final elevated = o.kind == ReevApprovalOptionKind.elevated;
    final accent = elevated ? c.destructive : c.foregroundSubtle;
    final r = context.shape.lgRadius;
    return Semantics(
      button: true,
      enabled: o.onTap != null,
      label: [
        stripBidiControls(o.label),
        if (o.tag != null) stripBidiControls(o.tag!),
      ].join(', '),
      excludeSemantics: true,
      onTap: o.onTap,
      child: ReevFocusRing(
        borderRadius: r,
        child: InkWell(
          borderRadius: r,
          onTap: o.onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(
              minHeight: ReevSpacing.minTouchTarget,
            ),
            child: Row(
              children: [
                if (o.icon != null) ...[
                  Icon(o.icon, size: 16, color: accent),
                  const SizedBox(width: ReevSpacing.s2),
                ],
                Expanded(
                  child: BidiText(
                    o.label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: t.sm.copyWith(
                      color: elevated
                          ? reevLegibleOn(
                              c.destructive,
                              c.popover,
                              c.foreground,
                            )
                          : reevLegibleText(
                              c.foregroundSubtle,
                              c.popover,
                              c.foreground,
                            ),
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ),
                if (o.tag != null) ...[
                  const SizedBox(width: ReevSpacing.s2),
                  Container(
                    padding: const EdgeInsetsDirectional.fromSTEB(6, 1, 6, 1),
                    decoration: BoxDecoration(
                      color: accent.withValues(alpha: 0.14),
                      borderRadius: context.shape.fullRadius,
                    ),
                    child: BidiText(
                      o.tag!,
                      maxLines: 1,
                      style: t.x2s.copyWith(
                        color: accent,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _FreeText extends StatefulWidget {
  const _FreeText({
    required this.hint,
    required this.sendLabel,
    required this.onSend,
    this.focusNode,
    this.onChanged,
  });
  final String hint;
  final String sendLabel;
  final ValueChanged<String> onSend;
  final FocusNode? focusNode;
  final ValueChanged<String>? onChanged;
  @override
  State<_FreeText> createState() => _FreeTextState();
}

class _FreeTextState extends State<_FreeText> {
  final _c = TextEditingController();
  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  void _send() {
    final v = _c.text.trim();
    if (v.isEmpty) return;
    widget.onSend(v);
    _c.clear();
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final t = context.typography;
    final can = _c.text.trim().isNotEmpty;
    OutlineInputBorder b(Color col, [double w = 1]) => OutlineInputBorder(
      borderRadius: context.shape.fullRadius,
      borderSide: BorderSide(color: col, width: w),
    );
    return Row(
      children: [
        Expanded(
          child: TextField(
            controller: _c,
            focusNode: widget.focusNode,
            onChanged: (v) {
              widget.onChanged?.call(v);
              setState(() {});
            },
            onSubmitted: (_) => _send(),
            textInputAction: TextInputAction.send,
            // The reference caps its deny/refine note and holds it to five
            // visible lines inside the row (PermissionDialog.tsx:1215-1252:
            // maxLength={MAX_PERMISSION_FEEDBACK_CHARS}, max-h-[5lh] with the
            // textarea scrolling inside). Uncapped, a pasted paragraph pushes
            // the option rows and Confirm off the sheet.
            //
            // The character bound is a deliberate deviation, not a guess: the
            // reference allows 4096 (MAX_PERMISSION_FEEDBACK_CHARS,
            // snapshot.ts:257) and we hold 1000 (kPermissionNoteMaxChars),
            // because five lines in a sheet on a phone is a note and 4096
            // characters is a document.
            minLines: 1,
            maxLines: kPermissionNoteVisibleLines,
            maxLength: kPermissionNoteMaxChars,
            buildCounter:
                (
                  context, {
                  required int currentLength,
                  required bool isFocused,
                  int? maxLength,
                }) => null,
            style: t.sm.copyWith(color: c.foreground),
            decoration: InputDecoration(
              hintText: widget.hint,
              hintStyle: t.sm.copyWith(
                color: reevLegibleText(
                  c.foregroundSubtlest,
                  c.input,
                  c.foreground,
                ),
              ),
              filled: true,
              fillColor: c.input,
              isDense: true,
              contentPadding: const EdgeInsetsDirectional.fromSTEB(
                14,
                9,
                14,
                9,
              ),
              border: b(c.inputBorder),
              enabledBorder: b(c.inputBorder),
              focusedBorder: b(c.inputBorderFocused, 1.5),
            ),
          ),
        ),
        const SizedBox(width: ReevSpacing.s2),
        Semantics(
          button: true,
          enabled: can,
          label: widget.sendLabel,
          excludeSemantics: true,
          onTap: can ? _send : null,
          child: SizedBox(
            width: ReevSpacing.minTouchTarget,
            height: ReevSpacing.minTouchTarget,
            child: IconButton(
              onPressed: can ? _send : null,
              style: IconButton.styleFrom(
                backgroundColor: can ? c.primary : c.secondary,
                foregroundColor: can
                    ? c.primaryForeground
                    : c.foregroundSubtlest,
              ),
              icon: const Icon(Icons.arrow_upward, size: 20),
            ),
          ),
        ),
      ],
    );
  }
}
