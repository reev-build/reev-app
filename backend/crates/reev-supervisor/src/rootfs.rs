//! Debian rootfs validation/commit (§36). Extraction itself is delegated to an
//! `Extractor` (busybox tar on device) so this stays testable.
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const ROOTFS_MARKER: &str = ".reev-rootfs-ready";
pub const ROOTFS_VERSION: &str = "trixie-arm64-20261205_05:24";
pub const ROOTFS_SHA256: &str = "534dfa7b43f6a222c7d88645a9a866769f3b4065b21f230fd72660642ceb6e6f";

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn matches_sha256(path: &Path, expected: &str) -> bool {
    sha256_file(path)
        .map(|d| d.eq_ignore_ascii_case(expected))
        .unwrap_or(false)
}

pub fn is_valid_tree(root: &Path) -> bool {
    let loader = root.join("lib/ld-linux-aarch64.so.1").is_file()
        || root
            .join("lib/aarch64-linux-gnu/ld-linux-aarch64.so.1")
            .is_file();
    root.join("bin/sh").exists()
        && root.join("bin/bash").exists()
        && root.join("etc/os-release").is_file()
        && loader
}

pub fn is_valid_rootfs(root: &Path, version: &str, sha: &str) -> bool {
    if !root.is_dir() {
        return false;
    }
    match fs::read_to_string(root.join(ROOTFS_MARKER)) {
        Ok(m) => m.contains(version) && m.contains(sha) && is_valid_tree(root),
        Err(_) => false,
    }
}

/// Never delete a bad rootfs: move aside to a unique `.backup-<ms>[-n]` sibling.
pub fn unique_backup(root: &Path, now_ms: u128) -> PathBuf {
    let parent = root.parent().unwrap_or(Path::new("."));
    let base = format!(
        "{}.backup-{}",
        root.file_name().unwrap().to_string_lossy(),
        now_ms
    );
    let mut cand = parent.join(&base);
    let mut n = 1;
    while cand.exists() {
        cand = parent.join(format!("{base}-{n}"));
        n += 1;
    }
    cand
}

pub trait Extractor {
    fn extract(&self, archive: &Path, dest: &Path) -> io::Result<()>;
}

pub const UPGRADE_FAILED_NOTE: &str = ".reev-upgrade-failed";

/// The one line a user is shown when the upgrade did not apply and the old tree is still serving.
/// English, and the only place this wording lives. The Arabic line belongs with the localized
/// strings batch and keys off the `ready-previous` status phase, not off this text.
pub const UPGRADE_FALLBACK_NOTICE: &str =
    "The app is running on the previous version of the Debian sandbox. The upgrade did not apply.";

/// Why the last upgrade did not apply, as `fall_back` recorded it; `None` when nothing recorded it
/// or the note is empty. The note is written inside the live tree, so a later successful upgrade
/// replaces it together with the tree.
pub fn upgrade_failed_note(root: &Path) -> Option<String> {
    let body = fs::read_to_string(root.join(UPGRADE_FAILED_NOTE)).ok()?;
    let body = body.trim();
    (!body.is_empty()).then(|| body.to_string())
}

/// A tree is restorable if it validates and carries a marker from some earlier version.
fn is_restorable(dir: &Path) -> bool {
    dir.is_dir() && dir.join(ROOTFS_MARKER).is_file() && is_valid_tree(dir)
}

/// Newest `<root>.backup-<ms>[-n]` sibling that is restorable.
fn best_backup(root: &Path) -> Option<PathBuf> {
    let parent = root.parent()?;
    let prefix = format!("{}.backup-", root.file_name()?.to_string_lossy());
    let mut best: Option<(u128, PathBuf)> = None;
    for e in fs::read_dir(parent).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(&prefix) else { continue };
        let ms: u128 = rest.split('-').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let path = e.path();
        if is_restorable(&path) && best.as_ref().map_or(true, |(b, _)| ms >= *b) {
            best = Some((ms, path));
        }
    }
    best.map(|(_, p)| p)
}

/// The upgrade failed. Keep (or restore) a working older tree if one exists and record why;
/// otherwise fail loudly. Nothing is deleted.
fn fall_back(root: &Path, now_ms: u128, err: io::Error) -> io::Result<bool> {
    if !is_restorable(root) {
        let Some(backup) = best_backup(root) else {
            return Err(err);
        };
        if root.exists() {
            fs::rename(root, unique_backup(root, now_ms))?;
        }
        fs::rename(&backup, root)?;
    }
    let _ = fs::write(root.join(UPGRADE_FAILED_NOTE), format!("rootfs upgrade failed: {err}\n"));
    Ok(false)
}

/// Verify archive, extract into a candidate dir, validate, write marker, then swap in.
/// The existing tree is only moved aside after the new one is complete. If the upgrade fails and
/// an older valid tree exists (at `root` or as a `.backup-*` sibling) it is kept/restored and
/// `Ok(false)` is returned with a note file; with nothing to fall back to it returns `Err`.
pub fn ensure_rootfs(
    root: &Path,
    archive: &Path,
    version: &str,
    sha: &str,
    candidate_dir: &Path,
    now_ms: u128,
    ex: &dyn Extractor,
) -> io::Result<bool> {
    if is_valid_rootfs(root, version, sha) {
        // A tree at the expected version is not an older one: a note left by an earlier failed
        // upgrade is stale, and leaving it would tell the user they are on the previous sandbox
        // when they are not.
        let _ = fs::remove_file(root.join(UPGRADE_FAILED_NOTE));
        return Ok(false);
    }
    if !matches_sha256(archive, sha) {
        return fall_back(root, now_ms, io::Error::other("rootfs archive checksum mismatch"));
    }
    if candidate_dir.exists() {
        let _ = fs::remove_dir_all(candidate_dir);
    }
    let built = (|| {
        fs::create_dir_all(candidate_dir)?;
        ex.extract(archive, candidate_dir)?;
        if !is_valid_tree(candidate_dir) {
            return Err(io::Error::other("extracted rootfs failed validation"));
        }
        fs::write(
            candidate_dir.join(ROOTFS_MARKER),
            format!("{version}\n{sha}\n"),
        )
    })();
    if let Err(e) = built {
        let _ = fs::remove_dir_all(candidate_dir);
        return fall_back(root, now_ms, e);
    }
    let mut moved: Option<PathBuf> = None;
    if root.exists() {
        let b = unique_backup(root, now_ms);
        if let Err(e) = fs::rename(root, &b) {
            let _ = fs::remove_dir_all(candidate_dir);
            return fall_back(root, now_ms, e);
        }
        moved = Some(b);
    }
    if let Err(e) = fs::rename(candidate_dir, root) {
        if let Some(b) = moved {
            let _ = fs::rename(&b, root);
        }
        let _ = fs::remove_dir_all(candidate_dir);
        return fall_back(root, now_ms, e);
    }
    Ok(true)
}
