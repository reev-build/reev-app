import 'dart:async';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_state/reev_state.dart'
    show attachmentMaxBytes, attachmentMaxCount, attachmentUploadsProvider;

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

const _extByMime = <String, String>{
  'image/png': 'png',
  'image/jpeg': 'jpg',
  'image/gif': 'gif',
  'image/webp': 'webp',
  'image/heic': 'heic',
};

/// A chip name for pasted content. The keyboard hands a `content://` URI and a
/// mime type, never a file name, so the name is built from the type.
String pastedAttachmentName(String mime) {
  final ext = _extByMime[mime];
  return ext == null ? 'pasted-file.bin' : 'pasted-image.$ext';
}

/// A paste the keyboard delivered as bytes rather than as a picked file
/// (reference handlePaste, useComposerAttachments.ts:854-900 @82a618d4). The
/// bytes register under a fresh upload id like any other pick, so the chip, the
/// upload and the send path are the same ones a file takes.
Future<void> pasteIntoComposer(BuildContext context, WidgetRef ref,
    ComposerKey key, KeyboardInsertedContent content) async {
  final bytes = content.data;
  if (bytes == null || bytes.isEmpty) return;
  if (attachmentRoom(ref, key) <= 0) {
    showAttachmentLimitToast(context);
    return;
  }
  final mime =
      content.mimeType.isEmpty ? 'application/octet-stream' : content.mimeType;
  final id = 'up-${ref.read(composerPortProvider).newCommandId()}';
  ref
      .read(attachmentRegistryProvider)
      .register(id, bytes, sessionId: () => key.sessionId, mime: mime);
  await ref
      .read(composerFlowProvider(key).notifier)
      .addAttachment(id, pastedAttachmentName(mime));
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

/// One file from a system pick, in the terms the upload needs. The picker's
/// own PlatformFile is a sealed type, so the flow takes this instead and the
/// multi-file path stays testable.
class PickedFileRef {
  const PickedFileRef({
    required this.name,
    required this.extension,
    required this.sizeBytes,
    required this.readBytes,
  });
  final String name;
  final String? extension;
  final int sizeBytes;
  final Future<Uint8List> Function() readBytes;
}

/// How many of [count] a fresh intake may take, given the composer's [room] and
/// how many chips that intake has already spent. One rule for every door: pick,
/// paste and share all ask this, so a test of the arithmetic covers all three.
int intakeTake(int count, {required int used, required int room}) {
  final left = room - used;
  if (left <= 0) return 0;
  return count <= left ? count : left;
}

/// The files a composer may still take: the reference caps a composer at
/// `MAX_CHAT_ATTACHMENTS` (chatAttachments.ts:40 @82a618d4) and warns when a
/// pick would go over it (useComposerAttachments.ts:717-725), rather than
/// accepting the extras silently.
List<PickedFileRef> capPickedFiles(List<PickedFileRef> picked,
    {required int existing}) {
  final take = intakeTake(picked.length,
      used: 0, room: attachmentMaxCount - existing);
  return take == picked.length ? picked : picked.sublist(0, take);
}

/// How many more attachments a composer can take right now, from its live
/// upload count. One number for every fresh intake (pick, paste, share), so no
/// door walks around the cap.
int attachmentRoom(WidgetRef ref, ComposerKey key) =>
    attachmentMaxCount - ref.read(attachmentUploadsProvider(key.scope)).length;

/// The reference warns every time an intake would go over the limit
/// (`chat.attachments.maxFiles`, useComposerAttachments.ts:717-725 @82a618d4).
void showAttachmentLimitToast(BuildContext context) => ReevToaster.show(
      context,
      message: context.r.chatAttachmentsMaxFiles(attachmentMaxCount),
      kind: ReevToastKind.warning,
    );

/// Every file from one system pick, registered in order. The picker itself is
/// the multi-file variant: the reference opens a multi-file attachment input
/// straight from the "+" menu row (useComposerAttachments.ts:836-843 and
/// prompt-editor/ChatPromptActionMenu.tsx:129-160 @82a618d4), so several files
/// arrive in one round trip and each becomes its own chip.
Future<void> ingestPickedAttachments({
  required List<PickedFileRef> files,
  required String Function() newId,
  required void Function(String id, Uint8List bytes, String mime) register,
  required void Function(String id) reject,
  required Future<void> Function(String id, String name) add,
  required bool Function() mounted,
}) async {
  for (final f in files) {
    if (!mounted()) return;
    final id = newId();
    await ingestPickedAttachment(
      id: id,
      name: f.name,
      extension: f.extension,
      sizeBytes: f.sizeBytes,
      readBytes: f.readBytes,
      register: (bytes, mime) => register(id, bytes, mime),
      reject: () => reject(id),
      add: add,
      mounted: mounted,
    );
    if (!mounted()) return;
  }
}

/// Composer "+" attach flow: the menu row opens the system picker directly, so
/// picking files is one step rather than a sheet and then a dialog (report row
/// 11; the sheet that used to sit here asked "Attachments" and then "Attach").
/// Picked bytes register under each upload id (lazy read at upload start,
/// draft-prewarm safe) and the flow uploads immediately when a session exists.
Future<void> pickComposerAttachment(
    BuildContext context, WidgetRef ref, ComposerKey key) async {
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

  final files = await FilePicker.pickFiles();
  if (files.isEmpty || !context.mounted) return;
  final picked = <PickedFileRef>[];
  for (final f in files) {
    picked.add(PickedFileRef(
      name: f.name,
      extension: f.extension,
      sizeBytes: await f.length() ?? 0,
      readBytes: f.readAsBytes,
    ));
  }
  if (!context.mounted) return;
  final capped = capPickedFiles(picked,
      existing: attachmentMaxCount - attachmentRoom(ref, key));
  if (capped.length < picked.length) showAttachmentLimitToast(context);
  if (capped.isEmpty) return;
  final port = ref.read(composerPortProvider);
  await ingestPickedAttachments(
    files: capped,
    newId: () => 'up-${port.newCommandId()}',
    register: (id, bytes, mime) => ref
        .read(attachmentRegistryProvider)
        .register(id, bytes, sessionId: () => key.sessionId, mime: mime),
    reject: (id) => ref.read(attachmentRegistryProvider).markTooLarge(id),
    add: (id, name) =>
        ref.read(composerFlowProvider(key).notifier).addAttachment(id, name),
    mounted: () => context.mounted,
  );
}
