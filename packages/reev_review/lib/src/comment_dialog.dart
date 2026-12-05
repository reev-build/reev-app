import 'package:material_ui/material_ui.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart' show DiffLine;

import 'controller.dart';
import 'strings.dart';

/// Asks for a comment on a hunk (or one [line] of it) and sends it to the
/// agent through [ReviewController.sendComment]. Shows a snackbar with the
/// outcome. Changes no file and no decision.
Future<void> showReviewCommentDialog(
  BuildContext context,
  ReviewController c,
  String path,
  int hunk, {
  DiffLine? line,
}) async {
  final s = ReviewStrings.of(context);
  final messenger = ScaffoldMessenger.maybeOf(context);
  final text = TextEditingController();
  final title = line == null
      ? s.t('commentTitleHunk', {'i': '${hunk + 1}'})
      : s.t('commentTitleLine', {'n': '${line.displayNumber ?? ''}'});
  final result = await showDialog<String>(
    context: context,
    builder: (ctx) => AlertDialog(
      title: Text(title),
      content: TextField(
        controller: text,
        autofocus: true,
        minLines: 2,
        maxLines: 6,
        textInputAction: TextInputAction.newline,
        decoration: InputDecoration(hintText: s.t('commentHint')),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(ctx).pop(),
          child: Text(s.t('commentCancel')),
        ),
        TextButton(
          onPressed: () => Navigator.of(ctx).pop(text.text),
          child: Text(s.t('commentSend')),
        ),
      ],
    ),
  );
  text.dispose();
  if (result == null || result.trim().isEmpty) return;
  final ok = await c.sendComment(path, hunk, result, line: line);
  messenger?.showSnackBar(
    SnackBar(content: Text(s.t(ok ? 'commentSent' : 'commentFailed'))),
  );
}
