import 'dart:io';
import 'dart:isolate';
import 'dart:ui' show AppLifecycleState;

import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:reev_state/reev_state.dart' show KvStore;
import 'package:reev_state/reev_ws_io.dart';

import 'bootstrap.dart';
import 'l10n/date_symbols.dart';
import 'launch.dart';
import 'perf/perf_trace.dart';
import 'shell/app_state.dart' show AppearanceKeys;
import 'shell/connection.dart';
import 'shell/demo.dart' show kReevDemo;
import 'shell/connection_store.dart';
import 'shell/file_kv_store.dart';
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
///
/// [embeddedSupported] is a test seam: null means the real platform check,
/// true runs the channel path on the host VM so failures can be tested there.
Future<HubConnection?> startEmbeddedHub(String clientId,
    {ReevRuntimeChannel? runtime,
    void Function(String phase)? onProgress,
    @visibleForTesting bool? embeddedSupported}) async {
  if (!(embeddedSupported ??
      (!kReevDemo && kReevEmbedded && Platform.isAndroid))) {
    return null;
  }
  if (kReevFfiHub) return _startFfiHub(clientId);
  final r = await (runtime ?? ReevRuntimeChannel()).startAndWaitResult(
      onProgress: onProgress, isForeground: _appIsForeground);
  final e = r.endpoint;
  embeddedStartError.value = e == null ? (r.error ?? 'hub start failed') : null;
  embeddedStartFailure.value = e == null ? r.failure : null;
  return e == null
      ? null
      : HubConnection(uri: e.wsUri, token: e.token, clientId: clientId);
}

/// True while the app is in the foreground. The boot wait counts only this time,
/// so a start the user backgrounds does not spend its budget on a screen nobody
/// is looking at. No binding (host tests, desktop) means nothing to pause for.
bool _appIsForeground() {
  try {
    final s = WidgetsBinding.instance.lifecycleState;
    return s == null || s == AppLifecycleState.resumed;
  } catch (_) {
    return true;
  }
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
    return HubConnection(uri: info.wsUri, token: info.token, clientId: clientId);
  } catch (e) {
    embeddedStartError.value = '$e';
    return null;
  }
}

/// Started at the first line of main(): the first-frame log measures from here,
/// so it covers everything main() does before runApp.
final Stopwatch launchClock = Stopwatch();

/// What main() reads before the first frame: the kv handle and the saved
/// language. Both are a small file in the support directory, not the hub.
class LaunchPrefs {
  const LaunchPrefs({required this.kv, this.locale});
  final KvStore kv;
  final Locale? locale;
}

/// Reads the saved language (and the kv handle) before the first frame, so the
/// splash does not show the phone's language to someone who set Reev to another
/// one. Null when even that cannot be read: the splash then resolves the
/// platform locale and the boot reports the saved one as soon as it has it.
Future<LaunchPrefs?> readLaunchPrefs() async {
  try {
    final dir = await getApplicationSupportDirectory();
    final kv = await FileKvStore.open(File('${dir.path}/$kvFileName'));
    final code = kv.getItem(AppearanceKeys.locale);
    return LaunchPrefs(
        kv: kv, locale: code == null ? null : Locale(code));
  } catch (e) {
    debugPrint('REEV launch: preferences unreadable before the first frame: $e');
    return null;
  }
}

/// The work main() does before the first frame: intl's date symbols, then the
/// saved language and the kv handle. Best effort on purpose - unguarded, a throw
/// in here escapes main(), runApp is never called, and the user is left on the
/// native launch window (a solid white item, res/drawable/launch_background.xml)
/// with no reason and no way forward, which is indistinguishable from a crash.
/// The boot repeats both steps behind the splash, where a second failure has a
/// panel and a Retry.
///
/// main() awaits this before runApp, and that ordering is asserted: the symbols
/// have to exist before the first frame can format a date. The injectable pair
/// exists so the swallow can be executed in a test: the real initDateSymbols
/// either works or the test cannot run at all, so a throwing stub is the only
/// way to reach the catch. Do not "simplify" them back into direct calls.
Future<LaunchPrefs?> preframeLaunchPrefs({
  Future<void> Function()? initSymbols,
  Future<LaunchPrefs?> Function()? readPrefs,
}) async {
  try {
    // Before anything can format a date: the splash resolves a locale and the
    // transcript timestamps are 12-hour via DateFormat, both of which throw for
    // a locale whose symbols were never loaded. ~50us, once.
    await (initSymbols ?? initDateSymbols)();
    // One platform channel and one small file read, then the frame: the hub
    // start is what used to block it, and that now runs behind the splash.
    return await (readPrefs ?? readLaunchPrefs)();
  } catch (e) {
    debugPrint('REEV launch: pre-frame step failed, the splash still paints: $e');
    return null;
  }
}

Future<void> main() async {
  launchClock.start();
  // Measured from the same clock as the first-frame log, so every number in the
  // launch record is on one timebase. Started before the binding: what main()
  // does before runApp is part of the cold start the user waits through.
  if (kPerfEnabled) PerfTrace.instance.start(launchClock);
  WidgetsFlutterBinding.ensureInitialized();
  if (kPerfEnabled) PerfTrace.instance.attach();
  final prefs = await preframeLaunchPrefs();
  if (kPerfEnabled) PerfTrace.instance.mark('prefs');
  runApp(ReevLaunch(
    startedAt: launchClock,
    initialLocale: prefs?.locale,
    boot: (onPhase, onLocale) =>
        bootReevApp(onPhase, prefs: prefs, onLocale: onLocale),
    readyBuilder: (ready) => ReevBootstrap(
      repo: ready.repo,
      envFactory: wsEnvFactory(ioWsConnector),
      initialConnection: ready.connection,
      embeddedStarter: () => startEmbeddedHub(ready.repo.clientId()),
      embeddedReset: () => ReevRuntimeChannel().resetLocalState(),
      tableSaver: (name, csv) async {
        final tmp = await getTemporaryDirectory();
        final f = await writeCsv(Directory('${tmp.path}/tables'), name, csv);
        // A cache path is not reachable from a file manager, so the file leaves
        // the app the way every other file does: the system chooser, with a
        // FileProvider read grant (reev_file_paths.xml serves root-path '.').
        // The user picks where it lands; nothing is written to a guessed
        // public directory, which on Android 13 means MediaStore and a
        // platform change. False means no chooser: the caller says so instead
        // of claiming the table was saved.
        return ReevRuntimeChannel().openExternal(f.path);
      },
    ),
  ));
}

/// Everything main() used to await before runApp, now run from the splash so
/// the first frame does not wait for the hub.
Future<LaunchReady> bootReevApp(
  void Function(LaunchPhase phase) onPhase, {
  LaunchPrefs? prefs,
  void Function(Locale locale)? onLocale,
}) async {
  onPhase(LaunchPhase.preparing);
  // Idempotent: initializeDateFormatting returns at once once the table is
  // built. It is repeated here so a pre-frame failure that stopped main() from
  // loading the symbols gets a second attempt inside the splash's own error
  // handling - a throw from here reaches the failure panel with a Retry
  // instead of leaving the launch window white.
  await initDateSymbols();
  var kv = prefs?.kv;
  if (kv == null) {
    // The fallback path: the preference was not readable before the frame, so
    // read it now and hand it to the splash once.
    final dir = await getApplicationSupportDirectory();
    kv = await FileKvStore.open(File('${dir.path}/$kvFileName'));
    final code = kv.getItem(AppearanceKeys.locale);
    if (code != null && code.isNotEmpty) onLocale?.call(Locale(code));
  }
  final repo = ConnectionRepository(kv,
      embeddedLocal: !kReevDemo && kReevEmbedded && Platform.isAndroid);
  onPhase(LaunchPhase.startingServices);
  final embedded = await startEmbeddedHub(repo.clientId(), onProgress: (phase) {
    if (phase == 'service-started') {
      if (kPerfEnabled) PerfTrace.instance.mark('service_started');
      onPhase(LaunchPhase.waiting);
    }
    // A start that follows a process death mid-unpack: the boot is redoing work
    // the last one never finished, and the launch log should say so.
    if (phase == 'interrupted-previous') {
      debugPrint(
          'REEV launch: the previous start was interrupted while unpacking the sandbox');
    }
  });
  // The two numbers the launch is judged by, recorded where they happen rather
  // than inferred from a screen recording: hub_ready is the endpoint the app
  // can talk to, hub_failed is a launch that ended on the connect screen.
  if (kPerfEnabled) {
    PerfTrace.instance.mark(embedded == null ? 'hub_failed' : 'hub_ready');
  }
  return LaunchReady(repo: repo, connection: embedded);
}
