import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart'
    show AlertDialog, TextButton, showDialog;
import 'package:reev_state/reev_state.dart' show kvStoreProvider;

import '../l10n/app_localization.dart';
import '../router.dart' show rootKey;
import 'runtime_channel.dart';

/// Current all-files access (null until first checked).
final allFilesAccessProvider = StateProvider<bool?>((ref) => null);

const _promptedKey = 'reev.files.prompted.v1';

Future<void> refreshAllFilesAccess(WidgetRef ref) async {
  ref.read(allFilesAccessProvider.notifier).state =
      await ReevRuntimeChannel().hasAllFilesAccess();
}

Future<void> requestAllFilesAccess(WidgetRef ref) async {
  await ReevRuntimeChannel().requestAllFilesAccess();
  await refreshAllFilesAccess(ref);
}

/// First run only: ask once, explaining why. Settings > Files stays the
/// place to change it later.
Future<void> maybePromptAllFiles(WidgetRef ref) async {
  try {
    final kv = ref.read(kvStoreProvider);
    if (kv.getItem(_promptedKey) != null) return;
    await refreshAllFilesAccess(ref);
    if (ref.read(allFilesAccessProvider) != false) {
      kv.setItem(_promptedKey, '1');
      return;
    }
    await Future<void>.delayed(const Duration(milliseconds: 1200));
    // The overlay sits below the Navigator, so Navigator.of/showDialog resolve.
    final ctx = rootKey.currentState?.overlay?.context;
    if (ctx == null || !ctx.mounted) return;
    kv.setItem(_promptedKey, '1');
    final r = ctx.r;
    final go = await showDialog<bool>(
      context: ctx,
      builder: (d) => AlertDialog(
        title: Text(r.filesAccessPromptTitle),
        content: Text(r.filesAccessPromptBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(d).pop(false),
            child: Text(r.commonCancel),
          ),
          TextButton(
            onPressed: () => Navigator.of(d).pop(true),
            child: Text(r.filesAccessGrant),
          ),
        ],
      ),
    );
    if (go == true) await requestAllFilesAccess(ref);
  } catch (_) {
    // No kv (tests) or no plugin: nothing to ask.
  }
}
