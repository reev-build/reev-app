//! Boot ownership for the all-Rust build: everything the retired Java supervisor did that was
//! not Node.
//!
//! After the Node removal the device still needs, in this order: a Debian rootfs unpacked from the
//! asset archive, a toolchain farm of applet symlinks pointing at `nativeLibraryDir`, and the
//! termux bridge started. (Reaping orphaned ssh-mux / agent processes after a kill was listed here
//! but has no implementation; a pure `orphan_pids` helper that nothing called was removed.) All of it used to
//! live in `NodeRuntimeSupervisor.startBlocking`; it now lives here, on the Rust side, because the
//! idempotency contract (marker + version + sha256, candidate dir, atomic rename) is already
//! implemented in [`crate::rootfs`] and because the hub owns the listener that decides when the
//! work is needed.
//!
//! Three properties this module is built around:
//!
//! * **Not before the UI needs it.** [`Bootstrap::spawn_after_listen`] runs the work on its own
//!   thread. The listener is already serving when it starts; a request that needs the rootfs calls
//!   [`Bootstrap::wait_ready`] and gets a bounded wait instead of the app blocking at boot.
//! * **Survives a kill and restart.** The marker check is the first thing [`Bootstrap::ensure`]
//!   does, so a restart is one `stat` and no work. A kill mid-extraction leaves only the candidate
//!   dir, which the next run discards and redoes - `ensure_rootfs` already renames the old tree to a
//!   unique `.backup-<ms>` sibling rather than deleting it.
//! * **Same stamp as the Java wrote.** `.reev-rootfs-ready` holding version and sha256, so a device
//!   that already has a valid rootfs does not re-extract on the first Rust boot.

use crate::rootfs::{self, Extractor, ROOTFS_MARKER};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Where the boot work reads from and writes to. Mirrors `RuntimePaths` for the parts it needs and
/// stays explicit about the rootfs, which `RuntimePaths` (a Node-era type) does not know about.
#[derive(Debug, Clone)]
pub struct BootPaths {
    /// `filesDir` on device: the rootfs and the toolchain farm live under it.
    pub files_dir: PathBuf,
    /// `cacheDir`: extraction scratch space (candidate dir + archive staging).
    pub cache_dir: PathBuf,
    /// `nativeLibraryDir`: the applet binaries the farm links to.
    pub native_dir: PathBuf,
    /// Where the packed rootfs archive sits inside the APK assets once extracted.
    pub rootfs_archive: PathBuf,
    /// Version and sha256 the archive is expected to have.
    pub rootfs_version: String,
    pub rootfs_sha: String,
}

impl BootPaths {
    pub fn rootfs_dir(&self) -> PathBuf {
        self.files_dir.join("debian-rootfs")
    }
    pub fn rootfs_candidate(&self) -> PathBuf {
        self.cache_dir.join("debian-rootfs.candidate")
    }
    pub fn farm_dir(&self) -> PathBuf {
        self.files_dir.join("toolchain-farm")
    }
    pub fn marker(&self) -> PathBuf {
        self.rootfs_dir().join(ROOTFS_MARKER)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootState {
    Idle,
    Running,
    Ready,
    Failed(String),
}

struct Shared {
    state: Mutex<BootState>,
    cv: Condvar,
    /// One run at a time; a second `ensure` waits for the first rather than racing it.
    busy: Mutex<()>,
    started: AtomicBool,
}

/// Boot work, idempotent and shareable. Cheap to clone behind an `Arc`.
pub struct Bootstrap {
    paths: BootPaths,
    ex: Arc<dyn Extractor + Send + Sync>,
    shared: Arc<Shared>,
}

impl Bootstrap {
    pub fn new(paths: BootPaths, ex: Arc<dyn Extractor + Send + Sync>) -> Self {
        Self {
            paths,
            ex,
            shared: Arc::new(Shared {
                state: Mutex::new(BootState::Idle),
                cv: Condvar::new(),
                busy: Mutex::new(()),
                started: AtomicBool::new(false),
            }),
        }
    }

    pub fn state(&self) -> BootState {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Why the last rootfs upgrade did not apply, when the tree now serving is an older one.
    /// Read from the note `ensure_rootfs` leaves in the live tree, so the answer cannot drift from
    /// what is on disk; `None` on a normal boot, on a first install, and after a later upgrade
    /// replaced the tree.
    pub fn upgrade_failed(&self) -> Option<String> {
        rootfs::upgrade_failed_note(&self.paths.rootfs_dir())
    }

    fn set(&self, s: BootState) {
        *self.shared.state.lock().unwrap_or_else(|e| e.into_inner()) = s;
        self.shared.cv.notify_all();
    }

    /// Ensure the rootfs and the toolchain farm exist. Returns `true` when this call did the work,
    /// `false` when everything was already in place (the restart path: one marker check, no work).
    pub fn ensure(&self) -> Result<bool, String> {
        let _busy = self.shared.busy.lock().unwrap_or_else(|e| e.into_inner());
        // Re-check under the lock: a concurrent caller may have just finished the job.
        if rootfs::is_valid_rootfs(&self.paths.rootfs_dir(), &self.paths.rootfs_version, &self.paths.rootfs_sha) {
            self.set(BootState::Ready);
            return Ok(false);
        }
        self.set(BootState::Running);
        // Elapsed time around the extraction, written where a device can be read without a
        // debugger: `<files>/rootfs-extract.json` plus one logcat line. A phone number is the only
        // number worth having here, and it cannot be produced by a desktop estimate.
        let started = Instant::now();
        let res = (|| -> Result<bool, String> {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            rootfs::ensure_rootfs(
                &self.paths.rootfs_dir(),
                &self.paths.rootfs_archive,
                &self.paths.rootfs_version,
                &self.paths.rootfs_sha,
                &self.paths.rootfs_candidate(),
                now_ms,
                self.ex.as_ref(),
            )
            .map_err(|e| format!("rootfs: {e}"))?;
            link_toolchain(&self.paths.native_dir, &self.paths.farm_dir(), APPLLETS)
                .map_err(|e| format!("toolchain farm: {e}"))?;
            Ok(true)
        })();
        if let Ok(true) = res {
            let elapsed = started.elapsed();
            self.record_extract_timing(elapsed);
        }
        match &res {
            Ok(_) => self.set(BootState::Ready),
            Err(e) => self.set(BootState::Failed(e.clone())),
        }
        res
    }

    /// Write the extraction duration for the next person who needs the real number.
    /// Best effort: a read-only or full filesystem must not fail a boot that already worked.
    fn record_extract_timing(&self, elapsed: Duration) {
        let ms = elapsed.as_millis() as u64;
        let archive_bytes = fs::metadata(&self.paths.rootfs_archive).map(|m| m.len()).unwrap_or(0);
        log::info!(
            target: "REEV",
            "REEV_BOOT_EXTRACT ms={} archive_bytes={} version={}",
            ms,
            archive_bytes,
            self.paths.rootfs_version
        );
        let body = format!(
            "{{\"ms\":{ms},\"archiveBytes\":{archive_bytes},\"version\":\"{}\"}}\n",
            self.paths.rootfs_version
        );
        let _ = fs::write(self.paths.files_dir.join("rootfs-extract.json"), body);
    }

    /// Wait until the boot work finished, bounded. A request that needs the rootfs calls this so a
    /// cold device waits for the extraction instead of failing, and a broken one fails loudly
    /// instead of hanging forever.
    pub fn wait_ready(&self, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match &*guard {
                BootState::Ready => return Ok(()),
                BootState::Failed(e) => return Err(e.clone()),
                _ => {}
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("bootstrap still {:?} after {timeout:?}", self.state()));
            }
            guard = self.shared.cv.wait_timeout(guard, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Start the boot work on its own thread. Called AFTER the hub listener is bound, so the UI is
    /// already being served while the rootfs unpacks. Safe to call twice: the second call returns
    /// without starting a second run.
    pub fn spawn_after_listen(self: &Arc<Self>) {
        if self.shared.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("reev-boot".into())
            .spawn(move || {
                // A failure is recorded in the state and surfaces through wait_ready; it must not
                // take the process down, because the UI and every non-rootfs route still work.
                let _ = me.ensure();
            });
    }
}

/// Applets the farm exposes. `exec -a <name>` resolves through these symlinks; the loader itself
/// lives in the rootfs.
pub const APPLLETS: &[&str] = &["bash", "busybox", "git", "ssh", "scp", "tar", "xz", "curl"];

/// Map an applet to the `nativeLibraryDir` name it links to. The APK ships them renamed with a
/// `lib` prefix and `.so` suffix so Android packages them; the farm restores the logical names.
pub fn native_name(logical: &str) -> String {
    match logical {
        "bash" => "libtbash.so".into(),
        "busybox" => "libtbusybox.so".into(),
        "git" => "libtgit.so".into(),
        other => format!("libt{other}.so"),
    }
}

/// Create the farm: one symlink per applet, pointing at `native_dir`. Idempotent - an existing
/// correct link is left alone, a wrong one is replaced. Missing binaries are skipped, not fatal:
/// a device that lacks `libtcurl.so` still gets the rest of the farm.
pub fn link_toolchain(native_dir: &Path, farm_dir: &Path, applets: &[&str]) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(farm_dir)?;
    let mut linked = vec![];
    for a in applets {
        let target = native_dir.join(native_name(a));
        if !target.exists() {
            continue;
        }
        let link = farm_dir.join(a);
        if let Ok(meta) = fs::symlink_metadata(&link) {
            if meta.file_type().is_symlink() && fs::read_link(&link).ok().as_deref() == Some(target.as_path()) {
                linked.push(link);
                continue;
            }
            fs::remove_file(&link)?;
        }
        std::os::unix::fs::symlink(&target, &link)?;
        linked.push(link);
    }
    Ok(linked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Writes a tree that passes `rootfs::is_valid_tree`, and counts how often it ran.
    struct Fake {
        runs: Arc<AtomicUsize>,
    }
    impl Extractor for Fake {
        fn extract(&self, _archive: &Path, dest: &Path) -> io::Result<()> {
            self.runs.fetch_add(1, Ordering::SeqCst);
            fs::create_dir_all(dest.join("bin"))?;
            fs::create_dir_all(dest.join("etc"))?;
            fs::create_dir_all(dest.join("lib"))?;
            fs::write(dest.join("bin/sh"), b"")?;
            fs::write(dest.join("bin/bash"), b"")?;
            fs::write(dest.join("etc/os-release"), b"ID=debian\n")?;
            fs::write(dest.join("lib/ld-linux-aarch64.so.1"), b"")?;
            Ok(())
        }
    }

    fn fixture() -> (tempfile::TempDir, BootPaths, Arc<AtomicUsize>) {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let cache = d.path().join("cache");
        fs::create_dir_all(&files).unwrap();
        fs::create_dir_all(&cache).unwrap();
        let archive = cache.join("rootfs.tar.xz");
        fs::write(&archive, b"archive").unwrap();
        let sha = rootfs::sha256_file(&archive).unwrap();
        let paths = BootPaths {
            files_dir: files,
            cache_dir: cache,
            native_dir: d.path().join("native"),
            rootfs_archive: archive,
            rootfs_version: "trixie-test".into(),
            rootfs_sha: sha,
        };
        let runs = Arc::new(AtomicUsize::new(0));
        (d, paths, runs)
    }

    #[test]
    fn ensure_extracts_once_then_a_restart_is_a_no_op() {
        let (_d, paths, runs) = fixture();
        let bs = Bootstrap::new(paths.clone(), Arc::new(Fake { runs: Arc::clone(&runs) }));
        assert_eq!(bs.ensure(), Ok(true), "first boot does the work");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(bs.state(), BootState::Ready);
        assert!(paths.marker().is_file(), "marker written where the Java wrote it");
        let marker = fs::read_to_string(paths.marker()).unwrap();
        assert!(marker.contains("trixie-test") && marker.contains(&paths.rootfs_sha));

        // Restart: a fresh Bootstrap over the same filesystem must not extract again.
        let bs2 = Bootstrap::new(paths.clone(), Arc::new(Fake { runs: Arc::clone(&runs) }));
        assert_eq!(bs2.ensure(), Ok(false), "restart is a marker check, not work");
        assert_eq!(runs.load(Ordering::SeqCst), 1, "no second extraction");
        assert_eq!(bs2.state(), BootState::Ready);
    }

    #[test]
    fn a_stale_rootfs_is_replaced_not_deleted() {
        let (_d, paths, runs) = fixture();
        fs::create_dir_all(paths.rootfs_dir().join("bin")).unwrap();
        fs::write(paths.rootfs_dir().join("bin/sh"), b"old").unwrap();
        let bs = Bootstrap::new(paths.clone(), Arc::new(Fake { runs: Arc::clone(&runs) }));
        assert_eq!(bs.ensure(), Ok(true));
        let parent = paths.rootfs_dir().parent().unwrap().to_path_buf();
        let backups: Vec<_> = fs::read_dir(&parent)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".backup-"))
            .collect();
        assert_eq!(backups.len(), 1, "the old tree is moved aside, never deleted");
    }

    #[test]
    fn a_checksum_mismatch_fails_loudly_and_leaves_no_marker() {
        let (_d, mut paths, runs) = fixture();
        paths.rootfs_sha = "0".repeat(64);
        let bs = Bootstrap::new(paths.clone(), Arc::new(Fake { runs: Arc::clone(&runs) }));
        let err = bs.ensure().unwrap_err();
        assert!(err.contains("checksum"), "got {err}");
        assert_eq!(runs.load(Ordering::SeqCst), 0, "nothing extracted from a bad archive");
        assert!(!paths.marker().exists(), "no marker on failure");
        assert!(matches!(bs.state(), BootState::Failed(_)));
        assert!(bs.wait_ready(Duration::from_millis(1)).is_err(), "a broken boot must not look ready");
    }

    #[test]
    fn the_fallback_is_readable_as_an_upgrade_that_did_not_apply() {
        let (_d, mut paths, runs) = fixture();
        // A working older tree in place and an archive that cannot be the expected one: the
        // fallback keeps the old tree, so boot succeeds on a sandbox that is one version behind.
        Fake { runs: Arc::clone(&runs) }
            .extract(&paths.rootfs_archive, &paths.rootfs_dir())
            .unwrap();
        fs::write(paths.marker(), b"trixie-old\n00\n").unwrap();
        paths.rootfs_sha = "0".repeat(64);
        let bs = Bootstrap::new(paths.clone(), Arc::new(Fake { runs }));
        assert_eq!(bs.ensure(), Ok(true), "the sandbox is usable, just older");
        assert_eq!(bs.state(), BootState::Ready);
        let note = bs.upgrade_failed().expect("the fallback must leave a readable reason");
        assert!(note.contains("checksum"), "the note says why: {note}");
        assert!(paths.marker().is_file(), "the old tree is still the one serving");
    }

    #[test]
    fn a_boot_with_nothing_to_report_reports_nothing() {
        let (_d, paths, runs) = fixture();
        let bs = Bootstrap::new(paths.clone(), Arc::new(Fake { runs }));
        assert_eq!(bs.ensure(), Ok(true));
        assert_eq!(bs.state(), BootState::Ready);
        assert_eq!(bs.upgrade_failed(), None, "a first install has no failed upgrade to report");
    }

    #[test]
    fn wait_ready_returns_once_the_work_lands() {
        let (_d, paths, runs) = fixture();
        let bs = Arc::new(Bootstrap::new(paths, Arc::new(Fake { runs })));
        let waiter = Arc::clone(&bs);
        let t = std::thread::spawn(move || waiter.wait_ready(Duration::from_secs(5)));
        bs.spawn_after_listen();
        assert_eq!(t.join().unwrap(), Ok(()));
        assert_eq!(bs.state(), BootState::Ready);
        bs.spawn_after_listen(); // second call is a no-op
    }

    #[test]
    fn the_farm_links_only_what_exists_and_is_idempotent() {
        let d = tempfile::tempdir().unwrap();
        let native = d.path().join("native");
        let farm = d.path().join("farm");
        fs::create_dir_all(&native).unwrap();
        fs::write(native.join("libtbash.so"), b"").unwrap();
        fs::write(native.join("libtbusybox.so"), b"").unwrap();
        let first = link_toolchain(&native, &farm, &["bash", "busybox", "git"]).unwrap();
        assert_eq!(first.len(), 2, "git has no binary, so it is skipped, not an error");
        let second = link_toolchain(&native, &farm, &["bash", "busybox", "git"]).unwrap();
        assert_eq!(second.len(), 2, "a second pass is idempotent");
        assert_eq!(fs::read_link(farm.join("bash")).unwrap(), native.join("libtbash.so"));
    }
}
