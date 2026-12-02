import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'editing.dart';
import 'find.dart';
import 'strings.dart';

/// Find / replace bar bound to a [CodeEditorController]. Options: match case,
/// whole word, regex. Shows "i of n"; next/prev move the selection; replace
/// and replace all edit through the controller so undo works.
class CodeFindBar extends StatefulWidget {
  const CodeFindBar({super.key, required this.controller, this.onClose});
  final CodeEditorController controller;
  final VoidCallback? onClose;

  @override
  State<CodeFindBar> createState() => _CodeFindBarState();
}

class _CodeFindBarState extends State<CodeFindBar> {
  final _q = TextEditingController();
  final _r = TextEditingController();
  CodeFindOptions _o = const CodeFindOptions();
  List<TextRange> _matches = const [];
  int _i = -1;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_recompute);
  }

  @override
  void dispose() {
    widget.controller.removeListener(_recompute);
    _q.dispose();
    _r.dispose();
    super.dispose();
  }

  void _recompute() {
    final m = findMatches(widget.controller.text, _o);
    if (!mounted) return;
    setState(() {
      _matches = m;
      if (_i >= m.length) _i = m.isEmpty ? -1 : 0;
    });
  }

  void _go(int delta) {
    if (_matches.isEmpty) return;
    final next = _i < 0
        ? (delta > 0 ? 0 : _matches.length - 1)
        : (_i + delta) % _matches.length;
    final r = _matches[next];
    widget.controller.selection = TextSelection(
      baseOffset: r.start,
      extentOffset: r.end,
    );
    setState(() => _i = next);
  }

  void _replaceOne() {
    if (_matches.isEmpty) return;
    final idx = _i < 0 ? 0 : _i;
    final res = replaceMatchAt(widget.controller.text, _o, _r.text, idx);
    if (res.count == 0) return;
    widget.controller.value = TextEditingValue(
      text: res.text,
      selection: TextSelection(
        baseOffset: res.selection.start,
        extentOffset: res.selection.end,
      ),
    );
    widget.controller.record();
    _recompute();
  }

  void _replaceAll() {
    final res = replaceAllMatches(widget.controller.text, _o, _r.text);
    if (res.count == 0) return;
    widget.controller.value = TextEditingValue(
      text: res.text,
      selection: const TextSelection.collapsed(offset: 0),
    );
    widget.controller.record();
    _i = -1;
    _recompute();
  }

  Widget _toggle(String label, String tip, bool on, ValueChanged<bool> set) {
    final colors = context.colors;
    return Semantics(
      button: true,
      toggled: on,
      label: tip,
      excludeSemantics: true,
      child: ReevFocusRing(
        child: InkWell(
          borderRadius: context.shape.fullRadius,
          onTap: () {
            set(!on);
            _recompute();
          },
          child: ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            child: Center(
              child: Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: ReevSpacing.s2,
                  vertical: ReevSpacing.s1,
                ),
                decoration: BoxDecoration(
                  color: on ? colors.selected : null,
                  borderRadius: context.shape.fullRadius,
                  border: Border.all(color: on ? colors.brand : colors.border),
                ),
                child: Text(
                  label,
                  style: context.typography.monoBase.copyWith(
                    color: colors.foreground,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _icon(IconData icon, String tip, VoidCallback? onTap) => Semantics(
    button: true,
    enabled: onTap != null,
    label: tip,
    excludeSemantics: true,
    child: ReevFocusRing(
      child: InkWell(
        borderRadius: context.shape.fullRadius,
        onTap: onTap,
        child: SizedBox(
          width: 44,
          height: 44,
          child: Icon(
            icon,
            size: 20,
            color: onTap == null
                ? context.colors.foregroundSubtlest
                : context.colors.foreground,
          ),
        ),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final s = CodeStrings.of(context);
    final colors = context.colors;
    final t = context.typography;
    final status = _o.invalidRegex
        ? s.t('badRegex')
        : _o.query.isEmpty
        ? ''
        : _matches.isEmpty
        ? s.t('noMatches')
        : s.t('matchOf', {
            'i': '${_i < 0 ? 0 : _i + 1}',
            'n': '${_matches.length}',
          });
    InputDecoration deco(String hint) => InputDecoration(
      isDense: true,
      hintText: hint,
      contentPadding: const EdgeInsetsDirectional.symmetric(
        horizontal: 12,
        vertical: 13,
      ),
      border: OutlineInputBorder(
        borderRadius: context.shape.fullRadius,
        borderSide: BorderSide(color: colors.inputBorder),
      ),
    );
    return Container(
      padding: const EdgeInsetsDirectional.fromSTEB(
        ReevSpacing.s2,
        ReevSpacing.s1,
        ReevSpacing.s1,
        ReevSpacing.s1,
      ),
      decoration: BoxDecoration(
        color: colors.surface,
        border: Border(bottom: BorderSide(color: colors.border)),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _q,
                  autocorrect: false,
                  enableSuggestions: false,
                  textDirection: TextDirection.ltr,
                  style: t.monoBase.copyWith(color: colors.foreground),
                  decoration: deco(s.t('find')),
                  onChanged: (v) {
                    _o = _o.copyWith(query: v);
                    _i = -1;
                    _recompute();
                  },
                  onSubmitted: (_) => _go(1),
                ),
              ),
              _icon(
                Icons.keyboard_arrow_up,
                s.t('prev'),
                _matches.isEmpty ? null : () => _go(-1),
              ),
              _icon(
                Icons.keyboard_arrow_down,
                s.t('next'),
                _matches.isEmpty ? null : () => _go(1),
              ),
              _icon(Icons.close, s.t('close'), widget.onClose),
            ],
          ),
          Row(
            children: [
              _toggle(
                'Aa',
                s.t('matchCase'),
                _o.caseSensitive,
                (v) => _o = _o.copyWith(caseSensitive: v),
              ),
              _toggle(
                'ab',
                s.t('wholeWord'),
                _o.wholeWord,
                (v) => _o = _o.copyWith(wholeWord: v),
              ),
              _toggle(
                '.*',
                s.t('regex'),
                _o.regex,
                (v) => _o = _o.copyWith(regex: v),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: Semantics(
                  liveRegion: true,
                  child: Text(
                    status,
                    style: t.sm.copyWith(
                      color: _o.invalidRegex
                          ? colors.destructive
                          : colors.foregroundSubtle,
                    ),
                  ),
                ),
              ),
            ],
          ),
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _r,
                  autocorrect: false,
                  enableSuggestions: false,
                  textDirection: TextDirection.ltr,
                  style: t.monoBase.copyWith(color: colors.foreground),
                  decoration: deco(s.t('replace')),
                ),
              ),
              const SizedBox(width: 4),
              ReevButton(
                label: s.t('replaceOne'),
                variant: ReevButtonVariant.secondary,
                size: ReevButtonSize.compact,
                onPressed: _matches.isEmpty ? null : _replaceOne,
              ),
              const SizedBox(width: 4),
              ReevButton(
                label: s.t('replaceAll'),
                variant: ReevButtonVariant.secondary,
                size: ReevButtonSize.compact,
                onPressed: _matches.isEmpty ? null : _replaceAll,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
