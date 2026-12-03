import 'dart:async';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_state/reev_state.dart' show attachmentMaxBytes;

import '../l10n/app_localization.dart';
import 'demo.dart';
import 'services.dart';

const _mimeByExt = <String, String>{
  'png': 'image/png',
  'jpg': 'image/jpeg',
  'jpeg': 'image/jpeg',
  'gif': 'image/gif',
  'webp': 'image/webp',
  'heic': 'image/heic',
  'pdf': 'application/pdf',
  'txt': 'text/plain',
  'csv': 'text/csv',
  'md': 'text/markdown',
  'json': 'application/json',
  'docx': 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
  'xlsx': 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
  'pptx': 'application/vnd.openxmlformats-officedocument.presentationml.presentation',
};

/// Real MIME for a picked file's extension; unknown or missing falls back to
/// octet-stream rather than a made-up `application/<ext>`.
String attachmentMimeFor(String? extension) {
  final e = extension?.toLowerCase().replaceFirst('.', '');
  return (e == null ? null : _mimeByExt[e]) ?? 'application/octet-stream';
}

/// True when a pick must be rejected without loading it (size known up front).
bool attachmentOversized(int sizeBytes) => sizeBytes > attachmentMaxBytes;

/// Registers a picked file and starts its upload. The size is checked BEFORE
/// [readBytes] runs, so an oversized pick is never loaded into memory; it is
/// added without registering bytes so the strip shows the failed state.
Future<void> ingestPickedAttachment({
  required String id,
  required String name,
  required String? extension,
  required int sizeBytes,
  required Future<Uint8List> Function() readBytes,
  required void Function(Uint8List bytes, String mime) register,
  required void Function() reject,
  required Future<void> Function(String id, String name) add,
  required bool Function() mounted,
}) async {
  if (attachmentOversized(sizeBytes)) {
    reject();
  } else {
    final bytes = await readBytes();
    if (!mounted()) return;
    register(bytes, attachmentMimeFor(extension));
  }
  await add(id, name);
}

/// Composer "+" attach flow (emulator finding: the button was never wired).
/// Opens a small sheet, then the system file picker; picked bytes register
/// under the upload id (lazy read at upload start, draft-prewarm safe) and
/// the flow uploads immediately when a session exists.
Future<void> pickComposerAttachment(
    BuildContext context, WidgetRef ref, ComposerKey key) async {
  final r = context.r;
  final go = await showModalBottomSheet<bool>(
    context: context,
    showDragHandle: true,
    builder: (c) => SafeArea(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
            child: Text(r.chatComposerAttachment,
                style: Theme.of(c).textTheme.titleSmall),
          ),
          ListTile(
            leading: const Icon(Icons.attach_file),
            title: Text(r.composerAttach),
            minTileHeight: 48,
            onTap: () => Navigator.of(c).pop(true),
          ),
        ],
      ),
    ),
  );
  if (go != true || !context.mounted) return;

  if (kReevDemo) {
    // Scripted attachment so the emulator exercises the strip + upload states.
    const id = 'demo-attach-1';
    ref
        .read(attachmentRegistryProvider)
        .register(id, Uint8List.fromList('demo'.codeUnits),
            sessionId: () => key.sessionId);
    await ref
        .read(composerFlowProvider(key).notifier)
        .addAttachment(id, 'demo-notes.txt');
    return;
  }

  final result = await FilePicker.pickFiles();
  final f = result.firstOrNull;
  if (f == null || !context.mounted) return;
  final id = 'up-${ref.read(composerPortProvider).newCommandId()}';
  await ingestPickedAttachment(
    id: id,
    name: f.name,
    extension: f.extension,
    sizeBytes: await f.length() ?? 0,
    readBytes: f.readAsBytes,
    register: (bytes, mime) => ref
        .read(attachmentRegistryProvider)
        .register(id, bytes, sessionId: () => key.sessionId, mime: mime),
    reject: () => ref.read(attachmentRegistryProvider).markTooLarge(id),
    add: (id, name) =>
        ref.read(composerFlowProvider(key).notifier).addAttachment(id, name),
    mounted: () => context.mounted,
  );
}
