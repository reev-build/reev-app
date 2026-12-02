import 'dart:async';

import 'package:flutter/services.dart' show MissingPluginException, PlatformException;
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart'
    show AlertDialog, TextButton, showDialog;
import 'package:reev_state/reev_state.dart' show kvStoreProvider;

import '../l10n/app_localization.dart';
import '../router.dart' show rootKey;
import '../screens/folder_picker.dart';
import '../shell/host_services.dart';
import 'runtime_channel.dart';

/// Current all-files access (null until first checked).
final allFilesAccessProvider = StateProvider<bool?>((ref) => null);

const _promptedKey = 'reev.files.prompted.v1';

/// Re-entrancy guard: bootstrap can call [maybePromptAllFiles] again (retry
/// path) while the first call is still awaiting the channel or the dialog.
bool _promptInFlight = false;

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
  // The persisted flag is set before the dialog shows, so any answer -
  // including Cancel - is remembered and the prompt appears once per install.
  if (_promptInFlight) return;
  _promptInFlight = true;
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
  } finally {
    _promptInFlight = false;
  }
}

/// Folder flow: all-files access -> system picker -> access/addRoot ->
/// [onPicked] (the caller makes it the workspace). Without the native picker
/// (no plugin, provider folder) it falls back to the hub directory browser.
Future<void> browseWorkspaceFolder({
  required BuildContext context,
  required WidgetRef ref,
  required void Function(String path) onPicked,
}) async {
  final ch = ReevRuntimeChannel();
  if (!await ch.hasAllFilesAccess()) {
    await requestAllFilesAccess(ref); // opens system settings; user retries
    return;
  }
  String? path;
  try {
    path = await ch.pickFolder();
    if (path == null) return; // cancelled
  } on MissingPluginException {
    if (!context.mounted) return;
    return showFolderPickerSheet(context: context, ref: ref, onSelect: onPicked);
  } on PlatformException catch (e) {
    if (e.code == 'UNSUPPORTED_FOLDER' && context.mounted) {
      return showFolderPickerSheet(context: context, ref: ref, onSelect: onPicked);
    }
    return;
  }
  final rpc = ref.read(hostRpcProvider);
  try {
    await rpc?.call('host/access/addRoot', {'path': path});
  } catch (_) {
    // Root registration failed: still open the folder; the hub will refuse
    // reads outside its roots and the file panel shows that.
  }
  onPicked(path);
}
