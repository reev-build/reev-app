use crate::ServiceResult;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

fn path_mutex(path: &Path) -> std::sync::Arc<std::sync::Mutex<()>> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static M: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut g = M.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    g.entry(path.to_path_buf()).or_default().clone()
}

/// In-process mutex per path plus a best-effort cross-process exclusive lock on `<file>.lock` held while `f` runs.
/// Android storage (and some other filesystems) reports `lock() not supported`; any failure to take the file lock
/// degrades to the in-process mutex only (writes stay atomic via tmp + rename).
pub fn with_file_lock<T>(path: &Path, f: impl FnOnce() -> ServiceResult<T>) -> ServiceResult<T> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let m = path_mutex(path);
    let _guard = m.lock().unwrap_or_else(|e| e.into_inner());
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(sibling(path, ".lock")).ok();
    let held = lock.as_ref().map(|l| l.lock().is_ok()).unwrap_or(false);
    let r = f();
    if held {
        if let Some(l) = &lock {
            let _ = l.unlock();
        }
    }
    r
}

/// Write via temp file in the same directory then rename. `private` => mode 0600 on unix.
pub fn atomic_write(path: &Path, data: &[u8], private: bool) -> ServiceResult<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let tmp = sibling(
        path,
        &format!(".tmp-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)),
    );
    let res = (|| -> std::io::Result<()> {
        let mut o = OpenOptions::new();
        o.create_new(true).write(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f: File = o.open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(res?)
}

/// Move a corrupt file aside, returning the backup path.
pub fn backup_corrupt(path: &Path) -> Option<PathBuf> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let b = sibling(path, &format!(".corrupt-{ts}"));
    fs::rename(path, &b).ok().map(|_| b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_runs_closure_and_is_reentrant_across_paths() {
        let d = std::env::temp_dir().join(format!("fsu-{}", std::process::id()));
        let p = d.join("a.json");
        let r = with_file_lock(&p, || {
            atomic_write(&p, b"{}", false)?;
            // a different path inside the closure must not deadlock
            with_file_lock(&d.join("b.json"), || Ok(5))
        })
        .unwrap();
        assert_eq!(r, 5);
        let _ = fs::remove_dir_all(&d);
    }
}
