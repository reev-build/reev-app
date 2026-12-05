import 'dart:io';
import 'dart:isolate';

import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:reev_state/reev_ws_io.dart';

import 'bootstrap.dart';
import 'launch.dart';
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
    {ReevRuntimeChannel? runtime,
    void Function(String phase)? onProgress}) async {
  if (kReevDemo || !kReevEmbedded || !Platform.isAndroid) return null;
  if (kReevFfiHub) return _startFfiHub(clientId);
  final r = await (runtime ?? ReevRuntimeChannel())
      .startAndWaitResult(onProgress: onProgress);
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

/// Started at the first line of main(): the first-frame log measures from here,
/// so it covers everything main() does before runApp.
final Stopwatch launchClock = Stopwatch();

Future<void> main() async {
  launchClock.start();
  WidgetsFlutterBinding.ensureInitialized();
  // Paint before the hub exists. Awaiting the embedded start here (it waits up
  // to 20 s on the runtime channel) made a cold start a blank window with no
  // splash, and a slow start showed an error screen instead of an app that at
  // least renders. The splash now carries the real step and the elapsed time.
  runApp(ReevLaunch(
    startedAt: launchClock,
    boot: bootReevApp,
    readyBuilder: (ready) => ReevBootstrap(
      repo: ready.repo,
      envFactory: wsEnvFactory(ioWsConnector),
      initialConnection: ready.connection,
      embeddedStarter: () => startEmbeddedHub(ready.repo.clientId()),
      embeddedReset: () => ReevRuntimeChannel().resetLocalState(),
      tableSaver: (name, csv) async {
        final tmp = await getTemporaryDirectory();
        await writeCsv(Directory('${tmp.path}/tables'), name, csv);
      },
    ),
  ));
}

/// Everything main() used to await before runApp, now run from the splash so
/// the first frame does not wait for it.
Future<LaunchReady> bootReevApp(void Function(LaunchPhase phase) onPhase) async {
  onPhase(LaunchPhase.preparing);
  final dir = await getApplicationSupportDirectory();
  final kv = await FileKvStore.open(File('${dir.path}/reev_prefs.json'));
  final repo = ConnectionRepository(kv,
      embeddedLocal: !kReevDemo && kReevEmbedded && Platform.isAndroid);
  onPhase(LaunchPhase.startingServices);
  final embedded = await startEmbeddedHub(repo.clientId(), onProgress: (phase) {
    if (phase == 'service-started') onPhase(LaunchPhase.waiting);
  });
  return LaunchReady(repo: repo, connection: embedded);
}
