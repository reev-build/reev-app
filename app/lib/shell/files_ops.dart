import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import 'all_files_access.dart';
import 'host_services.dart';
import 'hub_error_text.dart';

/// Hub `file` channel (absolute paths; allowed roots only). Each command takes
/// one named JSON object. There is exactly one channel and it is singular:
/// `host/files/...` answers nowhere, which is why a save from the files screen
/// failed while the same operation succeeded one letter away.
class FilesOps {
  FilesOps(this._rpc);
  final HostRpc _rpc;

  Future<Object?> _f(String cmd, Map<String, dynamic> p) =>
      _rpc('host/file/$cmd', p);

  /// Full text of [path], or null when the hub reports it as binary.
  Future<String?> readText(String path) async {
    final r = await _f('readTextFile', {'path': path});
    if (r is! Map) return null;
    if (r['isBinary'] == true) return null;
    return '${r['content'] ?? ''}';
  }

  Future<void> write(String path, String content) =>
      _f('writeTextFile', {'path': path, 'content': content, 'overwrite': true});
  // Same channel: createFile, createDirectory, deletePath, rename{path,newPath}.
  Future<void> create(String path, {required bool dir}) =>
      _f(dir ? 'createDirectory' : 'createFile', {'path': path});
  Future<void> delete(String path) => _f('deletePath', {'path': path, 'recursive': true});
  Future<void> rename(String from, String to) => _f('rename', {'path': from, 'newPath': to});
}

String parentOf(String p) {
  final i = p.replaceAll(RegExp(r'/+$'), '').lastIndexOf('/');
  return i <= 0 ? '/' : p.substring(0, i);
}

String joinPath(String dir, String name) =>
    dir.endsWith('/') ? '$dir$name' : '$dir/$name';

/// A hub refusal because the path is outside every granted root.
bool isOutsideRootError(Object e) => RegExp(
        r'outside|not allowed|allowed root|forbidden|denied|eacces|permission',
        caseSensitive: false)
    .hasMatch('$e');

/// Name prompt; null when cancelled or empty. Names cannot contain '/'.
Future<String?> askName(BuildContext context,
    {required String label, String initial = '', required String ok, required String cancel}) {
  final ctl = TextEditingController(text: initial);
  return showDialog<String>(
    context: context,
    builder: (ctx) => AlertDialog(
      backgroundColor: ctx.colors.background,
      content: TextField(
        controller: ctl,
        autofocus: true,
        decoration: InputDecoration(labelText: label),
        onSubmitted: (v) => Navigator.of(ctx).pop(v.trim()),
      ),
      actions: [
        TextButton(
            style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(cancel)),
        TextButton(
            style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
            onPressed: () => Navigator.of(ctx).pop(ctl.text.trim()),
            child: Text(ok)),
      ],
    ),
  ).then((v) => (v == null || v.isEmpty || v.contains('/')) ? null : v);
}

Future<bool> askConfirm(BuildContext context,
    {required String title, required String ok, required String cancel}) async {
  final v = await showDialog<bool>(
    context: context,
    builder: (ctx) => AlertDialog(
      backgroundColor: ctx.colors.background,
      title: Text(title),
      actions: [
        TextButton(
            style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(cancel)),
        TextButton(
            style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(ok)),
      ],
    ),
  );
  return v == true;
}

/// Failure UI: outside-root errors offer to grant access / pick a folder,
/// anything else shows a toast with the hub's message.
Future<void> showFilesError(BuildContext context, WidgetRef ref, Object e,
    {required VoidCallback onGranted}) async {
  final r = context.r;
  if (needsFilesGrant(
      granted: ref.read(allFilesAccessProvider), outsideRoot: isOutsideRootError(e))) {
    final go = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: ctx.colors.background,
        title: Text(r.filesAccessPromptTitle),
        content: Text(r.filesAccessPromptBody),
        actions: [
          TextButton(
              style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(r.commonCancel)),
          TextButton(
              style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
              onPressed: () => Navigator.of(ctx).pop(true),
              child: Text(r.filesAccessGrant)),
        ],
      ),
    );
    if (go == true && context.mounted) {
      await browseWorkspaceFolder(
          context: context, ref: ref, onPicked: (_) => onGranted());
    }
    return;
  }
  ReevToaster.show(context,
      message: hubErrorText(context, e, fallback: r.cmdNotSupportedYet),
      kind: ReevToastKind.warning);
}
