import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

import '../l10n/app_localization.dart';

/// The output of one background bash command, read from the row that carries
/// it rather than from a copy taken when the tab opened.
///
/// The row is the live value: `output.text` is one of the transport's stream
/// paths and the session controller pushes a new state on every frame, so
/// selecting the row by [workId] and rebuilding follows a running command with
/// no polling and no protocol command. The tab names the work; the registry
/// supplies the listenable; this widget reads whatever is there now.
///
/// Four states, and each says what it is rather than showing an empty box:
/// the session is gone, the command has produced nothing yet, the command is
/// running with nothing to show, and output (possibly cut, with the file that
/// holds the rest).
class BashOutputPane extends StatelessWidget {
  const BashOutputPane({
    super.key,
    required this.workId,
    required this.state,
    this.onOpenFullFile,
    this.onRetry,
  });

  /// The background work this pane is about. The row carries it beside the
  /// tool call id; they are different id spaces and only this one names the
  /// work that `cancelBackgroundWork` takes.
  final String workId;

  /// The session's live pane state, or null when that session is not open -
  /// a restored tab can name a session that no longer exists.
  final ValueListenable<SessionPaneState>? state;

  /// Opens the file the command wrote its full output to. Null when the host
  /// has no way to open it, and then no control offers to.
  final void Function(String path)? onOpenFullFile;

  /// Retry the command. Null when there is nothing to retry with.
  final VoidCallback? onRetry;

  static ToolCallRow? rowFor(SessionPaneState s, String workId) {
    for (final r in s.rows) {
      if (r is ToolCallRow && r.payload['workId'] == workId) return r;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final listenable = state;
    if (listenable == null) {
      return _Message(text: r.bashOutputErrorUnavailable);
    }
    return ValueListenableBuilder<SessionPaneState>(
      valueListenable: listenable,
      builder: (context, s, _) {
        final row = rowFor(s, workId);
        if (row == null) {
          return _Message(text: r.bashOutputEmpty);
        }
        final text = row.payload['output'] as String?;
        final truncated = row.payload['truncated'] == true;
        final path = row.payload['outputPath'] as String?;
        if ((text == null || text.isEmpty) && row.running) {
          // Running with nothing yet is a different thing from empty, and the
          // reader deserves to be told which.
          return _Message(text: r.bashOutputStatusRunning);
        }
        if (text == null || text.isEmpty) {
          return _Message(text: r.bashOutputEmpty);
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (truncated)
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 12, 0),
                child: Text(
                  r.chatToolCallTaskOutputTruncated,
                  key: const Key('bashOutputTruncated'),
                  style: context.typography.xs
                      .copyWith(color: context.colors.foregroundSubtle),
                ),
              ),
            if (truncated && path != null && onOpenFullFile != null)
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(12, 4, 12, 0),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: TextButton(
                    key: const Key('bashOutputFullFile'),
                    onPressed: () => onOpenFullFile!(path),
                    child: Text(r.bashOutputFullFile),
                  ),
                ),
              ),
            Expanded(
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(12),
                child: SelectableText(
                  text,
                  key: const Key('bashOutputText'),
                  style: context.typography.xs.copyWith(
                    fontFamily: 'monospace',
                    color: context.colors.foreground,
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _Message extends StatelessWidget {
  const _Message({required this.text});
  final String text;
  @override
  Widget build(BuildContext context) => Center(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Text(
            text,
            key: const Key('bashOutputMessage'),
            textAlign: TextAlign.center,
            style: context.typography.sm
                .copyWith(color: context.colors.foregroundSubtle),
          ),
        ),
      );
}
