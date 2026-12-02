import 'dart:async';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_composer/reev_composer.dart';

import '../l10n/app_localization.dart';
import 'demo.dart';
import 'services.dart';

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
  final bytes = await f.readAsBytes();
  if (!context.mounted) return;
  final id = 'up-${ref.read(composerPortProvider).newCommandId()}';
  ref.read(attachmentRegistryProvider).register(id, bytes,
      sessionId: () => key.sessionId,
      mime: f.extension == null ? 'application/octet-stream' : 'application/${f.extension}');
  await ref.read(composerFlowProvider(key).notifier).addAttachment(id, f.name);
}
