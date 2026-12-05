import 'package:flutter/services.dart' show KeyDownEvent, LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

/// Inline editor for a sent user message.
///
/// Replaces the bubble in place (reference ConversationRowView: when editing,
/// the row returns a shell with the composer in it and the bubble is not
/// rendered at all). The submit action is Send, not Save: the host truncates
/// the conversation at this message and reruns from here, which is a send, not
/// a correction. Cancel is an icon, the two labels exist as tooltips.
class UserEditRow extends StatefulWidget {
  const UserEditRow({
    super.key,
    required this.initialText,
    required this.onCancel,
    required this.onSend,
    this.sending = false,
  });

  final String initialText;
  final VoidCallback onCancel;
  final ValueChanged<String> onSend;
  final bool sending;

  @override
  State<UserEditRow> createState() => _UserEditRowState();
}

class _UserEditRowState extends State<UserEditRow> {
  late final TextEditingController _c =
      TextEditingController(text: widget.initialText);
  late final FocusNode _focus = FocusNode(debugLabel: 'user-edit');

  @override
  void dispose() {
    _c.dispose();
    _focus.dispose();
    super.dispose();
  }

  /// Send is offered only when there is something to send. The host also
  /// refuses an empty edit, and an empty edit would rerun the turn for the
  /// same answer.
  bool get _canSend =>
      !widget.sending && _c.text.trim().isNotEmpty;

  void _submit() {
    if (!_canSend) return;
    widget.onSend(_c.text.trim());
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final colors = context.colors;
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 12, 4),
      child: Container(
        decoration: BoxDecoration(
          color: colors.card,
          borderRadius: BorderRadius.circular(14),
          border: Border.all(color: colors.border),
        ),
        padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 8, 4),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Focus(
              onKeyEvent: (node, event) {
                if (event is KeyDownEvent &&
                    event.logicalKey == LogicalKeyboardKey.escape) {
                  widget.onCancel();
                  return KeyEventResult.handled;
                }
                return KeyEventResult.ignored;
              },
              child: TextField(
                key: const Key('user-edit-field'),
                controller: _c,
                focusNode: _focus,
                autofocus: true,
                maxLines: null,
                minLines: 1,
                style: context.typography.base,
                decoration: InputDecoration(
                  border: InputBorder.none,
                  isDense: true,
                  hintText: r.chatMessageEdit,
                ),
                onChanged: (_) => setState(() {}),
                onSubmitted: (_) => _submit(),
              ),
            ),
            Row(children: [
              IconButton(
                key: const Key('user-edit-cancel'),
                tooltip: r.commonCancel,
                icon: const Icon(Icons.close, size: 18),
                onPressed: widget.sending ? null : widget.onCancel,
              ),
              const Spacer(),
              IconButton(
                key: const Key('user-edit-send'),
                tooltip: r.chatSend,
                icon: const Icon(Icons.arrow_upward, size: 18),
                onPressed: _canSend ? _submit : null,
              ),
            ]),
          ],
        ),
      ),
    );
  }
}
