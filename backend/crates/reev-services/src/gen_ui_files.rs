//! Port of `packages/services/src/gen-ui/adapters/files.ts`: reading generated widget HTML
//! fragments from the host-owned output root, with the original's symlink/traversal/TOCTOU
//! defenses and exact error messages.
//!
//! The original reads only under the executor Host's fixed output root (forked sessions keep
//! parent files readable, so the session's generation directory is deliberately NOT the read
//! boundary). Defense layers, in order: absolute-path checks, lexical confinement to the
//! output root, per-segment symlink rejection from the canonical root, canonical-path escape
//! re-check, lstat size/type gate, O_NOFOLLOW open, dev/inode identity check between lstat
//! and open, 5 MB read cap, strict UTF-8, fragment shape check.

use crate::error::{ServiceError, ServiceResult};
use crate::gen_ui::validate_gen_ui_target;
use serde_json::Value;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::os::unix::fs::OpenOptionsExt;

/// `GEN_UI_HTML_MAX_BYTES` (shared/gen-ui/contract.ts).
pub const GEN_UI_HTML_MAX_BYTES: usize = 5_000_000;

fn inv(msg: &str) -> ServiceError {
    ServiceError::Invalid(msg.to_string())
}

/// `GenUiDocument`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenUiDocument {
    pub path: String,
    pub html: String,
}

/// `assertGenUiFragment`: <= 5 MB of UTF-8 and no document-level elements
/// (/<(?:!doctype\b|\/?(?:html|head|body)(?:\s|>))/iu).
pub fn assert_gen_ui_fragment(html: &str) -> ServiceResult<()> {
    if html.len() > GEN_UI_HTML_MAX_BYTES {
        return Err(inv("Gen UI file exceeds 5 MB"));
    }
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(?i)<(?:!doctype\b|/?(?:html|head|body)(?:\s|>))").unwrap());
    if re.is_match(html) {
        return Err(inv("Gen UI requires an HTML fragment"));
    }
    Ok(())
}

fn is_absolute(p: &str) -> bool {
    p.starts_with('/')
}

/// Node `path.normalize` (POSIX): collapse duplicate slashes, resolve `.`/`..` lexically,
/// keep a trailing slash (except for the root).
fn posix_normalize(p: &str) -> String {
    let abs = p.starts_with('/');
    let trailing = p.len() > 1 && p.ends_with('/');
    let mut out: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|s| *s != "..") {
                    out.pop();
                } else if !abs {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let mut r = String::new();
    if abs {
        r.push('/');
    }
    r.push_str(&out.join("/"));
    if r.is_empty() {
        r.push(if abs { '/' } else { '.' });
    }
    if trailing && r.len() > 1 && !r.ends_with('/') {
        r.push('/');
    }
    r
}

/// Node `path.relative(from, to)` for absolute POSIX paths: "" when equal, otherwise the
/// `..`-prefixed path from `from` to `to`.
fn posix_relative(from: &str, to: &str) -> String {
    let na = posix_normalize(from);
    let nb = posix_normalize(to);
    let a: Vec<&str> = na.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = nb.split('/').filter(|s| !s.is_empty()).collect();
    let mut i = 0;
    while i < a.len() && i < b.len() && a[i] == b[i] {
        i += 1;
    }
    let mut parts: Vec<String> = vec!["..".to_string(); a.len() - i];
    parts.extend(b[i..].iter().map(|s| s.to_string()));
    parts.join("/")
}

/// `readGenUiDocument`. `raw` is a `genUiStateTarget` (scope + absolute fragment path);
/// `output_root` is the Host-owned gen-ui output directory. Returns {path, html}.
pub fn read_gen_ui_document(raw: &Value, output_root: &str) -> ServiceResult<GenUiDocument> {
    read_gen_ui_document_with(raw, output_root, || {})
}

/// Test hook: `after_lstat` runs between the identity lstat and the open, so tests can swap
/// the file to exercise the dev/inode check deterministically.
pub fn read_gen_ui_document_with(raw: &Value, output_root: &str, after_lstat: impl FnOnce()) -> ServiceResult<GenUiDocument> {
    validate_gen_ui_target(raw)?;
    let input_path = raw.get("path").and_then(Value::as_str).unwrap_or_default();
    let workspace_path = raw.get("workspacePath").and_then(Value::as_str).unwrap_or_default();
    if !is_absolute(output_root) || !is_absolute(input_path) || !is_absolute(workspace_path) {
        return Err(inv("Invalid executor path"));
    }
    let root = posix_normalize(output_root);
    let file = posix_normalize(input_path);
    let child = posix_relative(&root, &file);
    if child.is_empty() || child == ".." || child.starts_with("../") || is_absolute(&child) {
        return Err(inv("Gen UI file is outside the host output directory"));
    }
    let canonical_root = fs::canonicalize(&root)?;
    let mut current = canonical_root.clone();
    for segment in child.split('/') {
        current.push(segment);
        if fs::symlink_metadata(&current)?.file_type().is_symlink() {
            return Err(inv("Gen UI does not read symbolic links"));
        }
    }
    let before = fs::symlink_metadata(&current)?;
    let canonical_file = fs::canonicalize(&current)?;
    let canonical_root_s = canonical_root.to_string_lossy().into_owned();
    let canonical_file_s = canonical_file.to_string_lossy().into_owned();
    let canonical_child = posix_relative(&canonical_root_s, &canonical_file_s);
    if canonical_child.is_empty()
        || canonical_child == ".."
        || canonical_child.starts_with("../")
        || is_absolute(&canonical_child)
    {
        return Err(inv("Gen UI file escaped the output directory"));
    }
    if !before.is_file() || before.len() > GEN_UI_HTML_MAX_BYTES as u64 {
        return Err(inv("Gen UI requires a regular file under 5 MB"));
    }
    after_lstat();
    let handle = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&current)?;
    let opened = handle.metadata()?;
    if !opened.is_file() || opened.dev() != before.dev() || opened.ino() != before.ino() {
        return Err(inv("Gen UI file changed while opening"));
    }
    let mut bytes = Vec::with_capacity(GEN_UI_HTML_MAX_BYTES.min(1 << 20));
    use std::io::Read;
    let mut take = handle.take(GEN_UI_HTML_MAX_BYTES as u64 + 1);
    take.read_to_end(&mut bytes)?;
    if bytes.len() > GEN_UI_HTML_MAX_BYTES {
        return Err(inv("Gen UI file exceeds 5 MB"));
    }
    let html = String::from_utf8(bytes).map_err(|_| inv("The encoded data was not valid for encoding utf-8"))?;
    assert_gen_ui_fragment(&html)?;
    Ok(GenUiDocument { path: file, html })
}
