import 'package:flutter/services.dart';
import '../l10n/app_localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart' as rs;

/// What the card sends back. The host maps it to
/// ReevInteractionCommands.resolveUserInput.
class UserInputAnswer {
  const UserInputAnswer.accept({this.content, this.optionId, this.freeText}) : action = 'accept';
  const UserInputAnswer.decline() : action = 'decline', content = null, optionId = null, freeText = null;
  const UserInputAnswer.cancel() : action = 'cancel', content = null, optionId = null, freeText = null;
  final String action;
  final Map<String, dynamic>? content;
  final String? optionId;
  final String? freeText;
}

class _S {
  const _S(this.submit, this.decline, this.hint, this.other, this.cancel);
  final String submit, decline, hint, other, cancel;
  static const en = _S('Submit', 'Skip', 'Type your answer', 'Other', 'Dismiss');
  static const ar = _S('إرسال', 'تخطي', 'اكتب إجابتك', 'أخرى', 'إغلاق');
}

/// Replaces the composer while an AskUserQuestion / elicitation is pending.
/// Questions, single and multi select, free text, and sensitive input.
/// Sensitive text lives only in this widget's state: it is obscured, has no
/// suggestions or autocorrect, is never written to a draft, and is dropped on
/// dispose. 44px hit areas, rows are 12px-radius cards (original shape).
class UserInputCard extends StatefulWidget {
  const UserInputCard({super.key, required this.interaction, required this.onAnswer});
  final rs.PendingInteraction interaction;
  final Future<void> Function(UserInputAnswer) onAnswer;
  @override
  State<UserInputCard> createState() => _UserInputCardState();
}

class _UserInputCardState extends State<UserInputCard> {
  final Map<int, Set<String>> _picked = {};
  final Map<int, String> _freeForQuestion = {};
  final _text = TextEditingController();
  bool _busy = false;

  rs.PendingInteraction get _i => widget.interaction;
  bool get _hasQuestions => _i.questions.isNotEmpty;

  @override
  void didUpdateWidget(UserInputCard old) {
    super.didUpdateWidget(old);
    if (old.interaction.interactionId != _i.interactionId) {
      _picked.clear();
      _freeForQuestion.clear();
      _text.clear();
    }
  }

  @override
  void dispose() {
    _text.clear();
    _text.dispose();
    super.dispose();
  }

  bool get _complete {
    if (_hasQuestions) {
      for (var q = 0; q < _i.questions.length; q++) {
        if ((_picked[q] ?? const {}).isEmpty) return false;
      }
      return true;
    }
    return _text.text.trim().isNotEmpty || (_picked[0] ?? const {}).isNotEmpty;
  }

  Future<void> _send(UserInputAnswer a) async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      await widget.onAnswer(a);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _submit() {
    if (!_complete) return;
    if (_hasQuestions) {
      final answers = <String, String>{};
      for (var q = 0; q < _i.questions.length; q++) {
        answers[_i.questions[q].question] = (_picked[q] ?? const {}).join(', ');
      }
      _send(UserInputAnswer.accept(content: {'answers': answers, 'annotations': <String, dynamic>{}}));
    } else {
      final opt = (_picked[0] ?? const {}).firstOrNull;
      _send(UserInputAnswer.accept(
          optionId: opt, freeText: _text.text.trim().isEmpty ? null : _text.text.trim()));
    }
  }

  @override
  Widget build(BuildContext context) {
    final ar = Localizations.localeOf(context).languageCode == 'ar';
    final s = ar ? _S.ar : _S.en;
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      container: true,
      liveRegion: true,
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: c.card,
          borderRadius: BorderRadius.circular(16),
          border: Border.all(color: c.border.withValues(alpha: 0.7)),
        ),
        child: ConstrainedBox(
          constraints: BoxConstraints(maxHeight: MediaQuery.sizeOf(context).height * 0.6),
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(12),
            child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
              if (_hasQuestions)
                for (var q = 0; q < _i.questions.length; q++) _question(context, q, s)
              else ...[
                if ((_i.prompt ?? '').isNotEmpty)
                  BidiText(_i.prompt!, style: t.base.copyWith(color: c.foreground)),
                const SizedBox(height: 8),
                if (_i.payload['options'] is List)
                  for (final o in (_i.payload['options'] as List))
                    if (o is Map)
                      _option(context,
                          key: ValueKey('ui.opt.${o['optionId'] ?? o['value']}'),
                          label: '${o['label'] ?? o['optionId'] ?? o['value']}',
                          selected: (_picked[0] ?? const {}).contains('${o['optionId'] ?? o['value']}'),
                          multi: false,
                          onTap: () => setState(() => _picked[0] = {'${o['optionId'] ?? o['value']}'})),
                if (_i.payload['freeText'] != false) _field(context, s, null),
              ],
              const SizedBox(height: 8),
              Row(children: [
                Semantics(
                  button: true,
                  label: s.cancel,
                  onTap: _busy ? null : () => _send(const UserInputAnswer.cancel()),
                  excludeSemantics: true,
                  child: InkWell(
                    key: const ValueKey('ui.cancel'),
                    onTap: _busy ? null : () => _send(const UserInputAnswer.cancel()),
                    borderRadius: BorderRadius.circular(12),
                    child: SizedBox(
                      width: ReevSpacing.minTouchTarget,
                      height: ReevSpacing.minTouchTarget,
                      child: Icon(Icons.close, size: 20, color: c.foregroundSubtle),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: _Btn(
                    key: const ValueKey('ui.decline'),
                    label: s.decline,
                    onTap: _busy ? null : () => _send(const UserInputAnswer.decline()),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: _Btn(
                    key: const ValueKey('ui.submit'),
                    label: context.r.chatElicitationSubmit,
                    primary: true,
                    onTap: (_busy || !_complete) ? null : _submit,
                  ),
                ),
              ]),
            ]),
          ),
        ),
      ),
    );
  }

  Widget _question(BuildContext context, int q, _S s) {
    final c = context.colors;
    final t = context.typography;
    final question = _i.questions[q];
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        if (question.header.isNotEmpty)
          BidiText(question.header.toUpperCase(),
              style: t.xs.copyWith(color: c.foregroundSubtlest, letterSpacing: hasCursiveLetters(question.header) ? 0 : 1.2, fontWeight: FontWeight.w500)),
        BidiText(question.question, style: t.base.copyWith(color: c.foreground)),
        const SizedBox(height: 6),
        for (final o in question.options)
          _option(context,
              key: ValueKey('ui.q$q.${o.value}'),
              label: o.label.isEmpty ? o.value : o.label,
              description: o.description,
              selected: (_picked[q] ?? const {}).contains(o.value),
              multi: question.multiSelect,
              onTap: () => setState(() {
                    final cur = {...(_picked[q] ?? const <String>{})};
                    if (question.multiSelect) {
                      cur.contains(o.value) ? cur.remove(o.value) : cur.add(o.value);
                      _picked[q] = cur;
                    } else {
                      _picked[q] = {o.value};
                    }
                  })),
        _field(context, s, q),
      ]),
    );
  }

  Widget _field(BuildContext context, _S s, int? q) {
    final c = context.colors;
    final sensitive = _i.sensitive;
    return Padding(
      padding: const EdgeInsets.only(top: 6),
      child: TextField(
        key: ValueKey(q == null ? 'ui.text' : 'ui.text.$q'),
        controller: q == null ? _text : null,
        obscureText: sensitive,
        enableSuggestions: !sensitive,
        autocorrect: !sensitive,
        enableIMEPersonalizedLearning: !sensitive,
        // The text is never persisted anywhere by this card.
        contextMenuBuilder: sensitive ? (ctx, st) => const SizedBox.shrink() : null,
        inputFormatters: const <TextInputFormatter>[],
        onChanged: (v) => setState(() {
          if (q != null) {
            // Free text for a question counts as its answer.
            _freeForQuestion[q] = v;
            _picked[q] = v.trim().isEmpty ? <String>{} : {v.trim()};
          }
        }),
        style: context.typography.base.copyWith(color: c.foreground),
        decoration: InputDecoration(
          isDense: true,
          hintText: s.hint,
          filled: true,
          fillColor: c.secondary,
          border: OutlineInputBorder(borderRadius: BorderRadius.circular(12), borderSide: BorderSide.none),
        ),
      ),
    );
  }

  Widget _option(BuildContext context,
      {required Key key,
      required String label,
      String? description,
      required bool selected,
      required bool multi,
      required VoidCallback onTap}) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      container: true,
      button: true,
      selected: selected,
      checked: multi ? selected : null,
      inMutuallyExclusiveGroup: multi ? null : true,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      child: GestureDetector(
        key: key,
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 2),
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: selected ? c.selected : c.secondary.withValues(alpha: 0.6),
                borderRadius: BorderRadius.circular(12),
                border: Border.all(color: selected ? c.border : c.border.withValues(alpha: 0.25)),
              ),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                child: Row(children: [
                  Icon(
                      multi
                          ? (selected ? Icons.check_box : Icons.check_box_outline_blank)
                          : (selected ? Icons.radio_button_checked : Icons.radio_button_unchecked),
                      size: 18,
                      color: selected ? c.foreground : c.foregroundSubtle),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      BidiText(label, style: t.base.copyWith(color: c.foreground)),
                      if (description != null && description.isNotEmpty)
                        BidiText(description, style: t.sm.copyWith(color: c.foregroundSubtle)),
                    ]),
                  ),
                ]),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Btn extends StatelessWidget {
  const _Btn({super.key, required this.label, required this.onTap, this.primary = false});
  final String label;
  final VoidCallback? onTap;
  final bool primary;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final enabled = onTap != null;
    return Semantics(
      container: true,
      button: true,
      enabled: enabled,
      label: label,
      onTap: onTap,
      excludeSemantics: true,
      child: GestureDetector(
        onTap: onTap,
        behavior: HitTestBehavior.opaque,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48),
          child: Center(
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: primary ? c.primary.withValues(alpha: enabled ? 1 : 0.4) : c.secondary,
                borderRadius: BorderRadius.circular(12),
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 36, minWidth: double.infinity),
                child: Center(
                  child: Text(label,
                      style: context.typography.sm.copyWith(
                          fontWeight: FontWeight.w500,
                          color: primary ? c.primaryForeground : c.foreground)),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
