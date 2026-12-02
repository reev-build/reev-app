//! Port of `projectMemoryStableRead.ts`: read a Project Memory file through one verified handle so a
//! concurrent symlink swap or in-place rewrite cannot make the preview read another file.
use std::{fs, io::Read, os::unix::fs::{MetadataExt, OpenOptionsExt}, path::Path};

pub const PREVIEW_MAX_BYTES: u64 = 5 * 1024 * 1024;
pub const PREVIEW_LIMIT_EXCEEDED: &str = "PROJECT_MEMORY_PREVIEW_LIMIT_EXCEEDED";
pub const FILE_CHANGED: &str = "PROJECT_MEMORY_FILE_CHANGED";

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
const O_NOFOLLOW: i32 = 0o400000;
#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
const O_NOFOLLOW: i32 = 0o100000;

#[derive(Debug, PartialEq)]
pub struct StableError { pub code: &'static str, pub message: String }

fn err(code: &'static str, message: String) -> StableError { StableError { code, message } }

#[derive(PartialEq)]
struct Snap { dev: u64, ino: u64, size: u64, mtime: (i64, i64), ctime: (i64, i64) }
fn snap(m: &fs::Metadata) -> Snap {
    Snap { dev: m.dev(), ino: m.ino(), size: m.size(), mtime: (m.mtime(), m.mtime_nsec()), ctime: (m.ctime(), m.ctime_nsec()) }
}

/// `validate_path` runs after the handle is open (the caller re-checks the path stays inside the memory root).
pub fn read_stable(file_name: &str, path: &Path, validate_path: impl FnOnce() -> Result<(), String>) -> Result<(String, f64), StableError> {
    let pre = fs::symlink_metadata(path).map_err(|e| err("io", e.to_string()))?;
    if !pre.is_file() || pre.file_type().is_symlink() {
        return Err(err("notRegularFile", format!("Project Memory file is not a regular file: {}", path.display())));
    }
    let mut f = fs::OpenOptions::new().read(true).custom_flags(O_NOFOLLOW).open(path).map_err(|e| err("io", e.to_string()))?;
    let opened = f.metadata().map_err(|e| err("io", e.to_string()))?;
    validate_path().map_err(|e| err("invalidPath", e))?;
    let post = fs::symlink_metadata(path).map_err(|_| err(FILE_CHANGED, changed(file_name)))?;
    if !opened.is_file() || !post.is_file() || post.file_type().is_symlink() || snap(&opened) != snap(&pre) || snap(&opened) != snap(&post) {
        return Err(err(FILE_CHANGED, changed(file_name)));
    }
    if opened.size() > PREVIEW_MAX_BYTES { return Err(too_big(file_name)) }
    let mut buf = Vec::new();
    (&mut f).take(PREVIEW_MAX_BYTES + 1).read_to_end(&mut buf).map_err(|e| err("io", e.to_string()))?;
    let fin = f.metadata().map_err(|e| err("io", e.to_string()))?;
    if snap(&opened) != snap(&fin) { return Err(err(FILE_CHANGED, changed(file_name))) }
    if buf.len() as u64 > PREVIEW_MAX_BYTES || fin.size() > PREVIEW_MAX_BYTES { return Err(too_big(file_name)) }
    let updated = fin.mtime() as f64 * 1000.0 + fin.mtime_nsec() as f64 / 1e6;
    Ok((String::from_utf8_lossy(&buf).into_owned(), updated))
}

fn changed(n: &str) -> String { format!("Project Memory file changed during preview: {n}") }
fn too_big(n: &str) -> StableError { err(PREVIEW_LIMIT_EXCEEDED, format!("Project Memory file exceeds the 5 MiB preview limit: {n}")) }
