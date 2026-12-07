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
import 'access_rpc.dart';
import 'runtime_channel.dart';

/// Current all-files access (null until first checked).
final allFilesAccessProvider = StateProvider<bool?>((ref) => null);

/// How many times the user dismissed the first-run prompt (v2: the old
/// `prompted.v1` flag was written before the dialog showed, so cancelling once
/// - or any early return - meant never asking again; it is ignored now).
const _declinesKey = 'reev.files.declines.v2';

/// The first-run prompt reappears on each launch until access is granted or
/// the user has dismissed it this many times. Settings > Files and any read
/// failure caused by missing access still offer the grant flow afterwards.
const kMaxFilesPromptDeclines = 3;

/// Pure decision: show the first-run prompt?
bool shouldPromptAllFiles({required bool? granted, required int declines}) =>
    granted == false && declines < kMaxFilesPromptDeclines;

/// A read failure should route to the grant flow when the hub refused the path
/// as outside its roots, or when Android all-files access is known missing
/// (a denied read on shared storage often surfaces as a generic error).
bool needsFilesGrant({required bool? granted, required bool outsideRoot}) =>
    outsideRoot || granted == false;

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

/// Asks (with an explanation) while access is missing. A decline is counted;
/// the flag is NOT written until the user actually taps Grant. Re-entrant safe.
Future<void> maybePromptAllFiles(WidgetRef ref) async {
  if (_promptInFlight) return;
  _promptInFlight = true;
  try {
    final kv = ref.read(kvStoreProvider);
    final declines = int.tryParse(kv.getItem(_declinesKey) ?? '') ?? 0;
    await refreshAllFilesAccess(ref);
    if (!shouldPromptAllFiles(
        granted: ref.read(allFilesAccessProvider), declines: declines)) {
      return;
    }
    await Future<void>.delayed(const Duration(milliseconds: 1200));
    // The overlay sits below the Navigator, so Navigator.of/showDialog resolve.
    final ctx = rootKey.currentState?.overlay?.context;
    if (ctx == null || !ctx.mounted) return;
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
    if (go == true) {
      // Opens the system "All files access" screen (ReevPlugin.kt).
      await requestAllFilesAccess(ref);
    } else {
      kv.setItem(_declinesKey, '${declines + 1}');
    }
  } catch (_) {
    // No kv (tests) or no plugin: nothing to ask.
  } finally {
    _promptInFlight = false;
  }
}

/// App-wide: re-reads the grant whenever the app resumes (back from the system
/// screen), not only while Settings is open. Read once from bootstrap.
final allFilesAccessWatcherProvider = Provider<void>((ref) {
  final obs = _ResumeObserver(() {
    final c = ReevRuntimeChannel();
    c.hasAllFilesAccess().then((v) {
      ref.read(allFilesAccessProvider.notifier).state = v;
    });
  });
  WidgetsBinding.instance.addObserver(obs);
  ref.onDispose(() => WidgetsBinding.instance.removeObserver(obs));
});

class _ResumeObserver with WidgetsBindingObserver {
  _ResumeObserver(this.onResume);
  final void Function() onResume;
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) onResume();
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
  final rpc = ref.read(hostRpcArgsProvider);
  try {
    if (rpc != null) await addRoot(rpc, path);
  } catch (_) {
    // Root registration failed: still open the folder; the hub will refuse
    // reads outside its roots and the file panel shows that.
  }
  onPicked(path);
}
