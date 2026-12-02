import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'spec.dart';
import 'theme.dart';

class PermissionOption {
  final String label;
  final String? description;
  const PermissionOption(this.label, [this.description]);
}

/// Docked in the composer slot (original part3b): "Permission required" card,
/// "Awaiting approval" row with file chip and diff counts, numbered options with a
/// rounded selected highlight, a last free-text option, footer hint, Confirm pill.
class PermissionPrompt extends StatefulWidget {
  final List<PermissionOption> options; // the free-text option is appended
  final String? fileName;
  final String? dir;
  final int added, removed;
  final void Function(int index, String? text) onConfirm;
  final ToolStrings l10n;
  const PermissionPrompt({
    super.key,
    required this.options,
    required this.onConfirm,
    this.fileName,
    this.dir,
    this.added = 0,
    this.removed = 0,
    this.l10n = const ToolStrings('en'),
  });

  /// The 4 standard choices from the original (Allow / Always / Full access / Deny).
  static List<PermissionOption> standard(ToolStrings l) => [
        PermissionOption(l.t('permAllow'), l.t('permAllowD')),
        PermissionOption(l.t('permAlways'), l.t('permAlwaysD')),
        PermissionOption(l.t('permFull'), l.t('permFullD')),
        PermissionOption(l.t('permDeny'), l.t('permDenyD')),
      ];

  @override
  State<PermissionPrompt> createState() => _PermissionPromptState();
}

class _PermissionPromptState extends State<PermissionPrompt> {
  int _sel = 0;
  final _text = TextEditingController();
  final _focus = FocusNode();
  final _textFocus = FocusNode();
  int get _count => widget.options.length + 1;
  bool get _freeSelected => _sel == widget.options.length;

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    _textFocus.dispose();
    super.dispose();
  }

  void _move(int d) {
    setState(() =>
        _sel = (_sel + d) % _count < 0 ? _count - 1 : (_sel + d) % _count);
    if (_freeSelected) {
      _textFocus.requestFocus();
    } else {
      _focus.requestFocus();
    }
  }

  void _confirm() {
    if (_freeSelected && _text.text.trim().isEmpty) return;
    widget.onConfirm(_sel, _freeSelected ? _text.text.trim() : null);
  }

  KeyEventResult _key(FocusNode n, KeyEvent e) {
    if (e is! KeyDownEvent) return KeyEventResult.ignored;
    final k = e.logicalKey;
    if (k == LogicalKeyboardKey.arrowDown ||
        (k == LogicalKeyboardKey.tab &&
            !HardwareKeyboard.instance.isShiftPressed)) {
      _move(1);
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.arrowUp ||
        (k == LogicalKeyboardKey.tab &&
            HardwareKeyboard.instance.isShiftPressed)) {
      _move(-1);
      return KeyEventResult.handled;
    }
    if (k == LogicalKeyboardKey.enter || k == LogicalKeyboardKey.numpadEnter) {
      _confirm();
      return KeyEventResult.handled;
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final l = widget.l10n;
    final ty = context.typography.base.copyWith(fontSize: 13);
    TextStyle mono(Color col) => TextStyle(
        color: col,
        fontSize: 12.5,
        fontFamily: ReevTypography.monoFamily,
        package: 'reev_design',
        fontFamilyFallback: ReevTypography.monoFallback);
    Widget option(int i) {
      final selected = _sel == i;
      final free = i == widget.options.length;
      final o = free ? null : widget.options[i];
      return Semantics(
        inMutuallyExclusiveGroup: true,
        selected: selected,
        button: true,
        label: free
            ? l.t('permTell')
            : '${i + 1}. ${o!.label}. ${o.description ?? ''}',
        child: InkWell(
          borderRadius: BorderRadius.circular(18),
          onTap: () {
            setState(() => _sel = i);
            free ? _textFocus.requestFocus() : _focus.requestFocus();
          },
          child: Container(
            constraints: const BoxConstraints(minHeight: 44),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
            decoration: BoxDecoration(
                color: selected ? c.foreground.withValues(alpha: 0.08) : null,
                borderRadius: BorderRadius.circular(18)),
            child:
                Row(crossAxisAlignment: CrossAxisAlignment.center, children: [
              SizedBox(
                  width: 24,
                  child: Text('${i + 1}.',
                      textDirection: TextDirection.ltr,
                      style: TextStyle(color: c.subtlest))),
              const SizedBox(width: 6),
              Expanded(
                child: free
                    ? TextField(
                        controller: _text,
                        focusNode: _textFocus,
                        onTap: () => setState(() => _sel = i),
                        onChanged: (_) => setState(() => _sel = i),
                        onSubmitted: (_) => _confirm(),
                        style: ty.copyWith(color: c.foreground),
                        decoration: InputDecoration(
                            isDense: true,
                            border: InputBorder.none,
                            hintText: l.t('permTell'),
                            hintStyle: TextStyle(color: c.subtlest)),
                      )
                    : Text.rich(TextSpan(children: [
                        TextSpan(
                            text: o!.label,
                            style: TextStyle(color: c.foreground)),
                        if (o.description != null)
                          TextSpan(
                              text: '  ${o.description}',
                              style: TextStyle(color: c.subtlest)),
                      ])),
              ),
            ]),
          ),
        ),
      );
    }

    return Focus(
      focusNode: _focus,
      onKeyEvent: _key,
      child: DefaultTextStyle.merge(
        style: ty,
        child: ReevFakeGlass(
          borderRadius: BorderRadius.circular(24),
          padding: const EdgeInsets.fromLTRB(12, 12, 12, 10),
          child:
              Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 4),
              child: Semantics(
                  header: true,
                  child: Text(l.t('permRequired'),
                      style: TextStyle(color: c.subtle))),
            ),
            if (widget.fileName != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(4, 10, 4, 6),
                child: Row(children: [
                  Icon(Icons.edit_outlined, size: 16, color: c.subtlest),
                  const SizedBox(width: 8),
                  Text(l.t('permAwaiting'),
                      style: TextStyle(color: c.subtlest)),
                  const SizedBox(width: 8),
                  Icon(Icons.insert_drive_file_outlined,
                      size: 16, color: c.subtle),
                  const SizedBox(width: 6),
                  Flexible(
                      child: Text(widget.fileName!,
                          overflow: TextOverflow.ellipsis,
                          textDirection: TextDirection.ltr,
                          style: TextStyle(color: c.subtle))),
                  if (widget.dir != null) ...[
                    const SizedBox(width: 8),
                    Flexible(
                        child: Text(widget.dir!,
                            overflow: TextOverflow.ellipsis,
                            textDirection: TextDirection.ltr,
                            style: TextStyle(color: c.subtlest))),
                  ],
                  if (widget.added + widget.removed > 0) ...[
                    const SizedBox(width: 8),
                    Text.rich(
                        TextSpan(children: [
                          TextSpan(
                              text: '+${widget.added}',
                              style: TextStyle(color: c.success)),
                          TextSpan(
                              text: ' -${widget.removed}',
                              style: TextStyle(color: c.destructive)),
                        ]),
                        textDirection: TextDirection.ltr,
                        style: mono(c.success)),
                  ],
                ]),
              ),
            for (var i = 0; i < _count; i++) option(i),
            const SizedBox(height: 6),
            Padding(
              padding: const EdgeInsets.only(left: 4, right: 4),
              child: Row(children: [
                Icon(Icons.info_outline, size: 16, color: c.subtlest),
                const SizedBox(width: 8),
                Expanded(
                    child: Text(l.t('permHint'),
                        style: TextStyle(color: c.subtlest, fontSize: 12))),
                const SizedBox(width: 8),
                ReevButton(
                    label: l.t('permConfirm'),
                    size: ReevButtonSize.compact,
                    onPressed: (_freeSelected && _text.text.trim().isEmpty)
                        ? null
                        : _confirm),
              ]),
            ),
          ]),
        ),
      ),
    );
  }
}
