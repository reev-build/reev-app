import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import 'all_files_access.dart';
import 'host_services.dart';
import 'hub_error_text.dart';

/// The hub's text limits (reev-protocol `files.rs`): a read with no `length`
/// returns at most 128 KiB, a `length` is clamped to 256 KiB, and a write over
/// 256 KiB is refused outright.
const int kTextReadDefaultBytes = 128 * 1024;
const int kTextReadMaxBytes = 256 * 1024;

/// One `readTextFile` reply.
///
/// [revision] is set only when the hub read the whole file from offset 0. That
/// string is the only proof a save can offer that it is not overwriting a
/// change made elsewhere, so a partial or truncated read carries no revision
/// and cannot be saved back.
class TextFileRead {
  const TextFileRead({
    required this.path,
    required this.content,
    required this.offset,
    required this.bytesRead,
    required this.totalBytes,
    required this.truncated,
    required this.isBinary,
    this.revision,
  });

  factory TextFileRead.fromWire(Map<dynamic, dynamic> m) {
    int i(String k) => m[k] is num ? (m[k] as num).toInt() : 0;
    final offset = i('offset');
    final bytesRead = i('bytesRead');
    final total = i('totalBytes');
    final binary = m['isBinary'] == true;
    final rev = m['revision'];
    return TextFileRead(
      path: '${m['path'] ?? ''}',
      content: binary ? '' : '${m['content'] ?? ''}',
      offset: offset,
      bytesRead: bytesRead,
      totalBytes: total,
      // Explicit, never implied: a truncated read must not look complete, even
      // when the hub leaves the flag out.
      truncated: m['truncated'] is bool
          ? m['truncated'] as bool
          : offset + bytesRead < total,
      isBinary: binary,
      revision: rev is String && rev.isNotEmpty ? rev : null,
    );
  }

  final String path, content;
  final int offset, bytesRead, totalBytes;
  final bool truncated, isBinary;
  final String? revision;

  /// Whole file, from byte 0, readable as text: the only state a save can be
  /// built from.
  bool get isWholeTextFile =>
      !isBinary && !truncated && offset == 0 && revision != null;
}

/// A save that cannot be built because the read it would be based on did not
/// cover the whole file. Raised instead of writing without a revision, which
/// the hub treats as create-only and then refuses with "Path already exists".
class TextEditUnavailable implements Exception {
  const TextEditUnavailable(this.path);
  final String path;
  @override
  String toString() =>
      'cannot save $path: the loaded read is partial, so it has no revision';
}

/// Hub `file` channel (absolute paths; allowed roots only). Each command takes
/// one named JSON object. There is exactly one channel and it is singular:
/// `host/files/...` answers nowhere, which is why a save from the files screen
/// failed while the same operation succeeded one letter away.
class FilesOps {
  FilesOps(this._rpc);
  final HostRpc _rpc;

  Future<Object?> _f(String cmd, Map<String, dynamic> p) =>
      _rpc('host/file/$cmd', p);

  /// Read text from [path]. Omit [length] for the hub's 128 KiB default; any
  /// length is clamped to 256 KiB, so a bigger file comes back truncated.
  Future<TextFileRead> readTextFile(String path,
      {int offset = 0, int? length}) async {
    final params = <String, dynamic>{'path': path};
    if (offset != 0) params['offset'] = offset;
    if (length != null) params['length'] = length;
    final r = await _f('readTextFile', params);
    return TextFileRead.fromWire(r is Map ? r : const {});
  }

  /// Full text of [path], or null when the hub reports it as binary.
  Future<String?> readText(String path) async {
    final r = await readTextFile(path);
    return r.isBinary ? null : r.content;
  }

  /// Save an edit over the file [read] came from.
  ///
  /// `writeTextFile` takes no `overwrite` flag: without `expectedRevision` the
  /// hub writes create-only and fails with "Path already exists", and with a
  /// stale one it fails with "File changed since it was loaded". So the
  /// revision is required here, and a partial read refuses rather than
  /// writing blindly over the rest of the file.
  Future<void> save(TextFileRead read, String content) async {
    final rev = read.revision;
    if (rev == null) throw TextEditUnavailable(read.path);
    await _f('writeTextFile', {
      'path': read.path,
      'content': content,
      'expectedRevision': rev,
    });
  }

  /// Create a file that must not exist yet: no revision, so the hub refuses an
  /// existing path.
  Future<void> createText(String path, String content) =>
      _f('writeTextFile', {'path': path, 'content': content});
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
