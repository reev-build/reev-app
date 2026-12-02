# REEV device build plan (Node CLI supervision + Android runtime)

Status: supervisor logic is built and tested on Linux x86_64 and cross-compiles (`cargo build --target aarch64-linux-android`, lib only). NOT yet linked into an APK or run on a device (no Android SDK/NDK/device here).

## Findings from the original (packages/mobile/android)
- Node = `libnode.so` (51 MB) + `librv_icudata.so` in `jniLibs/arm64-v8a`, executed from `nativeLibraryDir` (Android 10+ blocks exec from filesDir). `useLegacyPackaging=true` is required so libs are extracted.
- Server entry `node-assets/server/entry-http.cjs`, CLI `node-assets/cli/zcode.cjs` (CLI is a Node subprocess: Node cannot be dropped while the CLI stays TS).
- Clean env, port 3030, readiness = GET /api/server-info 200 within 90s, max 3 recoveries with 1/2/3s backoff, SIGTERM then kill after 3s.
- Optional local-debian mode: rootfs.tar.xz (sha256 pinned) extracted to filesDir/debian-rootfs, proot runs agent commands; workspace = rootfs/root/Reev.
- TLS: Termux-built node looks for /data/data/com.termux openssl.cnf; fix = empty OPENSSL_CONF + SSL_CERT_FILE from /system/etc/security/cacerts.

## Done in `reev-supervisor` (ported, tested: 11 tests)
config/env/argv (power modes nice+heap), restart policy, generation-token lifecycle, bounded log tail, spawn + output pump + exit watcher + readiness probe, stop with grace, rootfs verify/extract/validate/backup/atomic-commit (Extractor trait).

## Remaining, in order
1. FFI layer: cdylib `reev_hub_android` exposing `start/stop/state/tail` as C ABI or JNI (`unsafe` needed, so separate crate without the workspace forbid). Hub (reev-protocol hub) and supervisor in one process, Flutter talks to hub over loopback WS.
2. Android foreground service (see kotlin/ReevRuntimeService.kt skeleton): loads cdylib, builds RuntimePaths from Context, builds CA bundle, calls start, posts notification. Needs `FOREGROUND_SERVICE_SPECIAL_USE`, wake lock policy from original NodeRuntimeService.
3. Assets/jniLibs staging script: copy libnode.so, ICU, busybox/curl libs from the original tree into the Flutter android module; extract node-assets (web 62 MB, cli 36 MB, server 16 MB) at first run keyed by app update stamp.
4. Port remaining Java: CA bundle build, DNS resolv.conf, busybox applet farm links, ExecutionProfileStore, DatabaseProfileStore (Keystore), Termux bridge, browser backend (NativeWebView 1097 lines: keep as Kotlin plugin).
5. Flutter `flutter build apk --release --target-platform android-arm64` with the module; first device smoke: service reaches Ready, hub /ws handshake from Dart.
6. Tooling needed (absent here): Android SDK + NDK r26+, JDK 17, Flutter SDK, cargo-ndk, a device or emulator (arm64).

## Risks
- APK ~223 MB comes from node/ICU/termux; unchanged while the CLI stays Node.
- Boot cost is CLI cold start 10-12 s; original warm-boot (WARM_BOOT env) is carried over.

## FGS/runtime Kotlin skeletons (uncompiled, merged-64)
`android/kotlin/`: ReevNative (JNI: start/stop/state/selftest/browserAttach/browserReply), ReevRuntimeService (typed specialUse FGS, Stop action, channels, in-memory endpoint, CA bundle, attaches the WebView host), ReevCaBundle, ReevBrowserHost (R6 hardened WebView), ReevPlugin (MethodChannel reev/runtime: start, stop, endpoint, setSecure), ReevNotifier (in ReevRuntimeService.kt). `MANIFEST_SNIPPET.xml` is the runtime-delta one (specialUse + property, no REQUEST_IGNORE_BATTERY_OPTIMIZATIONS); `MANIFEST_HARDENING.xml` + `res-xml/` are the R11/R12 additions.
Not done (needs device/app lane): hub event hook that calls ReevNotifier when approvals or completions happen while backgrounded, idle auto-stop policy, push relay for Doze, Flutter-side POST_NOTIFICATIONS prompt, adding the plugin class to the Flutter app's registrant.
