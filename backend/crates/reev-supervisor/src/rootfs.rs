//! Debian rootfs validation/commit (§36). Extraction itself is delegated to an
//! `Extractor` (busybox tar on device) so this stays testable.
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const ROOTFS_MARKER: &str = ".reev-rootfs-ready";
pub const ROOTFS_VERSION: &str = "trixie-arm64-20261104_05-24";
pub const ROOTFS_SHA256: &str = "659fcd664e660281fa5f53a15faeaf1f1070bc1ca9da314dd224138d82d1dcc0";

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

/// Verify archive, extract into a candidate dir, validate, write marker, atomic rename.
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
        return Ok(false);
    }
    if root.exists() {
        fs::rename(root, unique_backup(root, now_ms))?;
    }
    if !matches_sha256(archive, sha) {
        return Err(io::Error::other("rootfs archive checksum mismatch"));
    }
    fs::create_dir_all(candidate_dir)?;
    let res = (|| {
        ex.extract(archive, candidate_dir)?;
        if !is_valid_tree(candidate_dir) {
            return Err(io::Error::other("extracted rootfs failed validation"));
        }
        fs::write(
            candidate_dir.join(ROOTFS_MARKER),
            format!("{version}\n{sha}\n"),
        )?;
        fs::rename(candidate_dir, root)
    })();
    if res.is_err() && candidate_dir.exists() {
        let _ = fs::remove_dir_all(candidate_dir);
    }
    res.map(|_| true)
}
