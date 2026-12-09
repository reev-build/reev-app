import 'package:flutter/services.dart' show KeyDownEvent, LogicalKeyboardKey;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../l10n/app_localization.dart';
import 'file_rewind.dart';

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
    this.rewind,
    this.onRewind,
    this.rewindBusy = false,
  });

  final String initialText;
  final VoidCallback onCancel;
  final ValueChanged<String> onSend;
  final bool sending;

  /// Whether this message may be resent with its turn's files reset, and why not
  /// when it may not. Null hides the entry: no preview capability, or a read-only
  /// session. The gate and the reason words are the reference's
  /// (v4/ConversationTurnGroup.tsx:1460-1469); the button sits where it does there,
  /// between cancel and send (v4/ConversationRowView.tsx:1255-1280).
  final FileRewindAvailability? rewind;

  /// Receives the draft as it stands: the reference submits the current text with
  /// `workspaceMode: "rewind"`, so the rewind and the send are one action.
  final ValueChanged<String>? onRewind;

  /// A preview is being fetched for this row; the button waits rather than
  /// opening a second one.
  final bool rewindBusy;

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

  /// The tooltip's two lines: the action's name, then the reason it is off.
  String _rewindHint(ReevL10n r) {
    final why = widget.rewind?.description(r);
    final title = r.chatEditResetConversationAndFilesTooltip;
    return why == null ? title : '$title\n$why';
  }

  bool get _canRewind =>
      widget.rewind?.enabled == true &&
      !widget.rewindBusy &&
      !widget.sending &&
      widget.onRewind != null &&
      _c.text.trim().isNotEmpty;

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
              if (widget.rewind != null)
                // Wrapped rather than given a tooltip on the button: a disabled
                // IconButton drops hover, and the reason it is disabled is the
                // whole point of this entry.
                Tooltip(
                  message: _rewindHint(r),
                  child: IconButton(
                    key: const Key('user-edit-rewind'),
                    icon: widget.rewindBusy
                        ? const SizedBox(
                            width: 16,
                            height: 16,
                            child: CircularProgressIndicator(strokeWidth: 2))
                        : const Icon(Icons.history, size: 18),
                    onPressed: _canRewind
                        ? () => widget.onRewind!(_c.text.trim())
                        : null,
                  ),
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
