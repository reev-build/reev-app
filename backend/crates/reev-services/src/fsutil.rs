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

/// Cross-process exclusive lock on `<file>.lock` held while `f` runs.
pub fn with_file_lock<T>(path: &Path, f: impl FnOnce() -> ServiceResult<T>) -> ServiceResult<T> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(sibling(path, ".lock"))?;
    lock.lock()?;
    let r = f();
    let _ = lock.unlock();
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
