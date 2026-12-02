//! Smoke checks that must pass on a real device/emulator. `run(dir)` uses only `dir` (pass
//! `context.cacheDir`/`filesDir` subfolder), never the network, never the real app data.
//! Output: JSON `{ok, device_info, checks:[{name, ok, ms, detail}]}`.
use reev_fts::durability::{CheckpointMode, RecoveryAction};
use reev_fts::{ExportOptions, FtsIndex, ImportMode, MessageRec, SearchOptions};
use reev_snapshots::{Config, Filter, RestoreOpts, SnapshotRequest, SnapshotStore};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn msg(i: usize, text: &str) -> MessageRec {
    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 20), seq: i as i64, role: "user".into(), ts: i as i64, text: text.into() }
}

type Check = fn(&Path) -> Result<String, String>;

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

fn sqlite_fts5(_: &Path) -> Result<String, String> {
    let c = rusqlite::Connection::open_in_memory().map_err(e)?;
    let v: String = c.query_row("select sqlite_version()", [], |r| r.get(0)).map_err(e)?;
    c.execute_batch("create virtual table t using fts5(x); insert into t values('hello'); ").map_err(e)?;
    let n: i64 = c.query_row("select count(*) from t where t match 'hello'", [], |r| r.get(0)).map_err(e)?;
    if n != 1 {
        return Err("fts5 match failed".into());
    }
    Ok(format!("sqlite {v}"))
}

fn fts_arabic_search(dir: &Path) -> Result<String, String> {
    let mut ix = FtsIndex::open(&dir.join("fts.sqlite")).map_err(e)?;
    ix.upsert_message(&msg(1, "السَّلامُ عليكم ورحمة الله")).map_err(e)?;
    ix.upsert_message(&msg(2, "hello world")).map_err(e)?;
    let h = ix.search("السلام", &SearchOptions::default()).map_err(e)?;
    if h.len() != 1 {
        return Err(format!("expected 1 hit, got {}", h.len()));
    }
    ix.deep_check().map_err(e)?;
    Ok("ok".into())
}

fn fts_wal_policy(dir: &Path) -> Result<String, String> {
    let mut ix = FtsIndex::open(&dir.join("wal.sqlite")).map_err(e)?;
    let recs: Vec<MessageRec> = (0..3000).map(|i| msg(i, &format!("message number {i} lorem ipsum"))).collect();
    ix.upsert_messages(&recs).map_err(e)?;
    ix.maintenance().map_err(e)?;
    let wal = dir.join("wal.sqlite-wal");
    let len = wal.metadata().map(|m| m.len()).unwrap_or(0);
    if len != 0 {
        return Err(format!("WAL not truncated: {len} bytes"));
    }
    let (_a, _b) = ix.wal_checkpoint(CheckpointMode::Passive).map_err(e)?;
    Ok("wal truncated".into())
}

fn fts_export_import(dir: &Path) -> Result<String, String> {
    let mut a = FtsIndex::open(&dir.join("a.sqlite")).map_err(e)?;
    a.upsert_messages(&(0..500).map(|i| msg(i, &format!("نص {i} export test"))).collect::<Vec<_>>()).map_err(e)?;
    let f = dir.join("x.reevfts");
    let rep = a.export_to(&f, &ExportOptions::default()).map_err(e)?;
    let mut b = FtsIndex::open(&dir.join("b.sqlite")).map_err(e)?;
    let r = b.import_from(&f, ImportMode::Merge).map_err(e)?;
    if r.messages_upserted != 500 || rep.messages != 500 {
        return Err(format!("{rep:?} {r:?}"));
    }
    // a truncated file must be rejected
    let bytes = std::fs::read(&f).map_err(e)?;
    std::fs::write(dir.join("cut.reevfts"), &bytes[..bytes.len() / 2]).map_err(e)?;
    if b.import_from(&dir.join("cut.reevfts"), ImportMode::Merge).is_ok() {
        return Err("truncated import was accepted".into());
    }
    Ok("roundtrip 500, truncated rejected".into())
}

fn fts_corruption_recovery(dir: &Path) -> Result<String, String> {
    let d = dir.join("rec");
    let p = d.join("fts.sqlite");
    {
        let mut ix = FtsIndex::open(&p).map_err(e)?;
        ix.upsert_messages(&(0..800).map(|i| msg(i, "recovery sample text")).collect::<Vec<_>>()).map_err(e)?;
        ix.backup_rotating(&d.join("fts-backups")).map_err(e)?;
        ix.maintenance().map_err(e)?;
    }
    let mut bytes = std::fs::read(&p).map_err(e)?;
    let mid = bytes.len() / 2;
    for b in &mut bytes[mid..mid + 4096] {
        *b = 0xA5;
    }
    std::fs::write(&p, bytes).map_err(e)?;
    let (ix, r) = FtsIndex::open_recovering(&p).map_err(e)?;
    if !matches!(r.action, RecoveryAction::RestoredBackup(_)) {
        return Err(format!("{:?}", r.action));
    }
    if ix.message_count().map_err(e)? != 800 {
        return Err("wrong row count after restore".into());
    }
    Ok("restored from backup".into())
}

fn snapshots_roundtrip(dir: &Path) -> Result<String, String> {
    let ws = dir.join("ws");
    std::fs::create_dir_all(&ws).map_err(e)?;
    std::fs::write(ws.join("a.txt"), "original").map_err(e)?;
    let mut st = SnapshotStore::open(&dir.join("snap"), Config::default()).map_err(e)?;
    let paths = [PathBuf::from("a.txt"), PathBuf::from("new.txt")];
    st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t1", workspace_root: &ws, paths: &paths, label: None }).map_err(e)?;
    std::fs::write(ws.join("a.txt"), "edited").map_err(e)?;
    std::fs::write(ws.join("new.txt"), "created").map_err(e)?;
    st.record_after_edit("s", "t1", &ws, &paths).map_err(e)?;
    let id = st.list(&Filter::default()).map_err(e)?[0].id;
    let rep = st.restore(id, &RestoreOpts::default()).map_err(e)?;
    if !rep.complete() || std::fs::read_to_string(ws.join("a.txt")).map_err(e)? != "original" || ws.join("new.txt").exists() {
        return Err(format!("restore wrong: {rep:?}"));
    }
    st.maintenance(true).map_err(e)?;
    st.deep_check().map_err(e)?;
    Ok("snapshot, restore, maintenance, index backup".into())
}

fn snapshots_recovery(dir: &Path) -> Result<String, String> {
    let ws = dir.join("ws2");
    std::fs::create_dir_all(&ws).map_err(e)?;
    std::fs::write(ws.join("a.txt"), "x").map_err(e)?;
    let sd = dir.join("snap2");
    {
        let mut st = SnapshotStore::open(&sd, Config::default()).map_err(e)?;
        st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t", workspace_root: &ws, paths: &[PathBuf::from("a.txt")], label: None }).map_err(e)?;
        st.backup_index().map_err(e)?;
    }
    std::fs::write(sd.join("index.sqlite"), vec![9u8; 20_000]).map_err(e)?;
    let _ = std::fs::remove_file(sd.join("index.sqlite-wal"));
    let (st, r) = SnapshotStore::open_recovering(&sd, Config::default()).map_err(e)?;
    if !matches!(r.action, reev_snapshots::durability::StoreRecoveryAction::RestoredBackup(_)) || st.list(&Filter::default()).map_err(e)?.len() != 1 {
        return Err(format!("{:?}", r.action));
    }
    Ok("index restored".into())
}

fn highlight_all(_: &Path) -> Result<String, String> {
    let samples: [(&str, &str); 13] = [("rs", "fn a() {}"), ("py", "def a(): pass"), ("js", "function a(){}"), ("ts", "let a: number = 1;"), ("json", "{\"a\":1}"), ("dart", "class A {}"), ("md", "# t\n"), ("yml", "a: 1\n"), ("toml", "a = 1\n"), ("kt", "fun a() {}"), ("sh", "echo hi"), ("html", "<p>x</p>"), ("css", "a { color: red }")];
    for (ext, src) in samples {
        let l = reev_highlight::Lang::from_extension(ext).ok_or(format!("no grammar {ext}"))?;
        reev_highlight::Highlight::new().highlight_range(l, src, 0, 5).map_err(|x| format!("{ext}: {x:?}"))?;
    }
    Ok("13 grammars".into())
}

fn secret_scan(_: &Path) -> Result<String, String> {
    if reev_snapshots::secrets::scan_text("AKIAIOSFODNN7EXAMPLE").is_empty() {
        return Err("AWS key not detected".into());
    }
    Ok("ok".into())
}

fn fts_bulk_perf(dir: &Path) -> Result<String, String> {
    let t = Instant::now();
    let mut ix = FtsIndex::open(&dir.join("perf.sqlite")).map_err(e)?;
    ix.upsert_messages(&(0..10_000).map(|i| msg(i, &format!("رسالة {i} some english words and more text to index"))).collect::<Vec<_>>()).map_err(e)?;
    let load = t.elapsed().as_millis();
    let t = Instant::now();
    let h = ix.search("english", &SearchOptions::default()).map_err(e)?;
    let q = t.elapsed().as_millis();
    if h.is_empty() {
        return Err("no hits".into());
    }
    Ok(format!("load 10k rows {load} ms, first query {q} ms (informational, budget: load < 20000, query < 1000)"))
}

const CHECKS: [(&str, Check); 10] = [
    ("sqlite_fts5", sqlite_fts5),
    ("fts_arabic_search", fts_arabic_search),
    ("fts_wal_policy", fts_wal_policy),
    ("fts_export_import", fts_export_import),
    ("fts_corruption_recovery", fts_corruption_recovery),
    ("snapshots_roundtrip", snapshots_roundtrip),
    ("snapshots_recovery", snapshots_recovery),
    ("highlight_all_grammars", highlight_all),
    ("secret_scan", secret_scan),
    ("fts_bulk_perf", fts_bulk_perf),
];

/// Runs every check in its own subfolder of `dir`. Never panics out (a panic becomes a failed check).
pub fn run(dir: &Path) -> Value {
    let _ = std::fs::create_dir_all(dir);
    let mut all_ok = true;
    let mut out = vec![];
    for (name, f) in CHECKS {
        let sub = dir.join(name);
        let _ = std::fs::remove_dir_all(&sub);
        let _ = std::fs::create_dir_all(&sub);
        let t = Instant::now();
        let r = std::panic::catch_unwind(|| f(&sub)).unwrap_or_else(|_| Err("panic".into()));
        let ms = t.elapsed().as_millis() as u64;
        let (ok, detail) = match r {
            Ok(d) => (true, d),
            Err(d) => (false, d),
        };
        all_ok &= ok;
        out.push(json!({"name": name, "ok": ok, "ms": ms, "detail": detail}));
    }
    json!({
        "ok": all_ok,
        "device_info": {"arch": std::env::consts::ARCH, "os": std::env::consts::OS, "pointer_bits": usize::BITS},
        "checks": out,
    })
}

/// C ABI twin: returns a malloc-free static-lifetime-leaked C string; free with `reev_smoke_free`.
/// # Safety
/// `dir` must be a valid NUL-terminated UTF-8 path.
#[no_mangle]
pub unsafe extern "C" fn reev_smoke_run(dir: *const std::ffi::c_char) -> *mut std::ffi::c_char {
    let d = std::ffi::CStr::from_ptr(dir).to_string_lossy().to_string();
    let s = run(Path::new(&d)).to_string();
    std::ffi::CString::new(s).unwrap_or_default().into_raw()
}

/// # Safety
/// `p` must come from `reev_smoke_run`.
#[no_mangle]
pub unsafe extern "C" fn reev_smoke_free(p: *mut std::ffi::c_char) {
    if !p.is_null() {
        drop(std::ffi::CString::from_raw(p));
    }
}

/// Kotlin: `object ReevNative { init { System.loadLibrary("reev_android_smoke") }; external fun runSmoke(dir: String): String }`
/// in package `dev.reev.smoke` (class `ReevNative`).
#[no_mangle]
pub extern "system" fn Java_dev_reev_smoke_ReevNative_runSmoke<'l>(mut env: jni::JNIEnv<'l>, _class: jni::objects::JClass<'l>, dir: jni::objects::JString<'l>) -> jni::sys::jstring {
    let d: String = env.get_string(&dir).map(|s| s.into()).unwrap_or_default();
    let report = if d.is_empty() { json!({"ok": false, "error": "empty dir"}) } else { run(Path::new(&d)) };
    env.new_string(report.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_checks_pass_on_host() {
        let d = tempfile::tempdir().unwrap();
        let r = super::run(d.path());
        assert_eq!(r["ok"], true, "{}", serde_json::to_string_pretty(&r).unwrap());
        assert_eq!(r["checks"].as_array().unwrap().len(), 10);
    }
}
