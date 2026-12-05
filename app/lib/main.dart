import 'dart:io';
import 'dart:isolate';

import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:reev_state/reev_ws_io.dart';

import 'bootstrap.dart';
import 'shell/connection.dart';
import 'shell/demo.dart' show kReevDemo;
import 'shell/connection_store.dart';
import 'shell/file_kv_store.dart';
import 'shell/hub_boot.dart';
import 'shell/hub_native.dart';
import 'shell/markdown_context.dart';
import 'shell/runtime_status.dart';
import 'shell/runtime_channel.dart';

/// Embedded in-process Rust hub (libreev_android.so). Default on Android
/// non-demo builds; REEV_EMBEDDED=false forces the connect screen.
const kReevEmbedded = bool.fromEnvironment('REEV_EMBEDDED', defaultValue: true);

/// Dev-only escape hatch: start the hub in the UI process over dart:ffi
/// instead of the Kotlin foreground service. Never set in release builds: the
/// FGS owns hub start/stop on Android, so the two paths must not both run.
const kReevFfiHub = bool.fromEnvironment('REEV_FFI_HUB', defaultValue: false);

/// Starts the hub and returns its loopback connection, or null (non-Android,
/// demo, REEV_EMBEDDED=false, or start failure -> the app falls back to the
/// saved connection / connect screen). On Android the Kotlin foreground
/// service owns the hub: it is started from this foreground launch and the
/// {port, token} endpoint comes over the in-process `reev/runtime` channel.
/// The port and token are per-launch, so this connection is never persisted.
Future<HubConnection?> startEmbeddedHub(String clientId,
    {ReevRuntimeChannel? runtime}) async {
  if (kReevDemo || !kReevEmbedded || !Platform.isAndroid) return null;
  if (kReevFfiHub) return _startFfiHub(clientId);
  final r = await (runtime ?? ReevRuntimeChannel()).startAndWaitResult();
  final e = r.endpoint;
  embeddedStartError.value = e == null ? (r.error ?? 'hub start failed') : null;
  if (e != null) markEmbeddedHubBootedAt();
  return e == null
      ? null
      : HubConnection(uri: e.wsUri, token: e.token, clientId: clientId);
}

Future<HubConnection?> _startFfiHub(String clientId) async {
  try {
    final d = await HubNative.dirs(
        getApplicationSupportDirectory, getTemporaryDirectory);
    final cfg = hubStartConfig(
        filesDir: d.filesDir,
        cacheDir: d.cacheDir,
        workspaceDir: d.workspaceDir);
    // Engine init can take a moment; keep it off the UI isolate.
    final info = await Isolate.run(() => HubNative.instance().start(cfg));
    embeddedStartError.value = null;
    markEmbeddedHubBootedAt();
    return HubConnection(uri: info.wsUri, token: info.token, clientId: clientId);
  } catch (e) {
    embeddedStartError.value = '$e';
    return null;
  }
}

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final dir = await getApplicationSupportDirectory();
  final kv = await FileKvStore.open(File('${dir.path}/reev_prefs.json'));
  final repo = ConnectionRepository(kv,
      embeddedLocal: !kReevDemo && kReevEmbedded && Platform.isAndroid);
  final embedded = await startEmbeddedHub(repo.clientId());
  runApp(ReevBootstrap(
    repo: repo,
    envFactory: wsEnvFactory(ioWsConnector),
    initialConnection: embedded,
    embeddedStarter: () => startEmbeddedHub(repo.clientId()),
    embeddedReset: () => ReevRuntimeChannel().resetLocalState(),
    tableSaver: (name, csv) async {
      final tmp = await getTemporaryDirectory();
      await writeCsv(Directory('${tmp.path}/tables'), name, csv);
    },
  ));
}
