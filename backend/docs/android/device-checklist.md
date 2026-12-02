# Real-device checklist: data layer

Everything below runs from the app's own storage (`filesDir` / `cacheDir`). Record results in a table: device model, Android version, ABI, page size (`adb shell getconf PAGE_SIZE`), result per item, numbers where asked.
Items marked (auto) are covered by `DataLayerSmokeTest` (docs/android/kotlin). Others are manual or adb-scripted.

## A. Link and load
- A1 (auto) `System.loadLibrary("reev_android_smoke")` succeeds on arm64-v8a. Check on a 4 KB device AND a 16 KB-page device or emulator image (Android 15 "16 KB" image): `getconf PAGE_SIZE` = 16384.
- A2 `unzip -v app.apk | grep libreev` shows the .so stored uncompressed, LOAD segments aligned 0x4000 (`scripts/build-android-smoke.sh` checks this).
- A3 No `git`, no Node, no network permission used: `adb shell dumpsys package <pkg> | grep -i INTERNET` is empty for the smoke APK.

## B. SQLite and FTS5 (auto)
- B1 bundled SQLite has FTS5 (`sqlite_fts5` check).
- B2 Arabic search with and without tashkeel (`fts_arabic_search`).
- B3 10k-row load and first query times (`fts_bulk_perf`). Budgets (proposal, not measured on a phone yet): load < 20 s, query < 1 s. Record the real numbers; they replace the host numbers (load 50k in 0.76 s, query 13.7 ms).
- B4 Database on `filesDir` (ext4/f2fs) and on a cache dir: both work. Do NOT test on external/shared storage or a FUSE path: SQLite WAL needs shared memory mapping.

## C. Durability (auto + manual)
- C1 (auto) WAL truncates after `maintenance` (`fts_wal_policy`).
- C2 (auto) Corrupt file recovered from the newest verified backup (`fts_corruption_recovery`, `snapshots_recovery`).
- C3 (auto) Export then import roundtrip; a truncated export is rejected (`fts_export_import`).
- M1 Force-stop during bulk write: call `ReevNative.runSmoke` in a loop from a debug activity (it writes 10k rows in `fts_bulk_perf`) and run `adb shell am force-stop <pkg>` at random moments 10 times. Then open the same FTS file with `FtsIndex::open_recovering` (via the app) and `deep_check()` must pass each time. The host equivalent is crates/reev-fts/tests/crash.rs.
- M2 Low-memory kill: `adb shell am kill <pkg>` while backgrounded with an export running. The previous export file is intact (the new one is `*.part` until finished).
- M3 Full disk: fill storage to < 5 MB free (`adb shell fallocate -l ...`), run an import. Expect an error, no partial rows, app still opens.
- M4 Reboot test: write, `adb reboot`, reopen. Data present (WAL is fsynced at checkpoint, last uncheckpointed commits may be lost only on power loss).
- M5 Backup/restore of app data (`adb backup` is gone on 12+; use Auto Backup/`bmgr` or device transfer): DB opens after restore; WAL/shm files absent is fine.

## D. Snapshots (auto + manual)
- D1 (auto) snapshot, edit, restore roundtrip with a created file removed (`snapshots_roundtrip`).
- M6 Path edge cases on the device filesystem: file names with Arabic letters, spaces, 255-byte names, a symlink pointing outside the workspace (must be Skipped, never followed).
- M7 Large file (> `max_file_bytes`, 8 MB) is Skipped with a reason and the rewind reports incomplete.
- M8 Git-less workspace: begin_turn/end_turn uses the manifest path; with feature `gix` and a real repo checked out on the device, the gix path is used (run only if the gix build is shipped; needs rustc >= 1.95).

## E. Highlight (auto)
- E1 all 13 grammars highlight a sample (`highlight_all_grammars`).
- M9 highlight a 1 MB source file range of 200 lines: measure time (budget proposal: < 150 ms).

## F. Battery and thermals (manual, 10 min)
- F1 index 50k messages while screen off: no ANR, process survives, CPU time noted (`adb shell dumpsys cpuinfo | grep <pkg>`).
