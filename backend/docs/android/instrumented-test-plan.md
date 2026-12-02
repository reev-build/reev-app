# Minimal Android instrumented test plan (for the emulator agent)

Scope: prove the Rust data layer works on Android with the same tests the host runs, in the smallest harness.

1. Build: `NDK=/path/to/ndk-r27c ABIS="aarch64 x86_64" scripts/build-android-smoke.sh <app>/src/androidTest/jniLibs` (Rust 1.90.0 from rust-toolchain.toml; the optional `gix` feature needs 1.95+ and is not part of this smoke).
2. Wire: docs/android/gradle-snippet.md and docs/android/kotlin/*.kt (package `dev.reev.smoke`; the JNI symbol is `Java_dev_reev_smoke_ReevNative_runSmoke`, so keep that package and class name).
3. Run on: (a) arm64 emulator or device, 4 KB pages; (b) Android 15 16 KB emulator image. `./gradlew connectedDebugAndroidTest`.
4. Pass criteria: `everyNativeCheckPasses` and `reportsTheRealAbi` green; the `REEV_SMOKE_REPORT` JSON has 10 checks, all `ok:true`.
5. Report back: the JSON (it carries per-check ms), `getconf PAGE_SIZE`, device model/API level.
6. Then the manual items in docs/android/device-checklist.md section C (M1 to M5) with `adb shell am force-stop`.
Failure triage: `loadLibrary` error mentioning alignment = a LOAD segment is not 0x4000; `no such module: fts5` = bundled SQLite not linked (rusqlite `bundled` feature); `unable to open database file` = the dir is not app-private storage.
Not covered here (separate tasks): UI, ONNX embedder, hub binding.
