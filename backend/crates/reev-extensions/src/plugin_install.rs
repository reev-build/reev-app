//! Git-source plugin installer (port of the CLI marketplace installer): HTTP archive at a
//! pinned sha (GitHub tarball), direct zip URLs, git-subdir via archive, and git clone as a
//! desktop-only fallback. Every remote source resolves to a pinned commit sha recorded in the
//! install report; archives extract through bounded, zip-slip-safe staging and land via atomic
//! rename. HTTP is ureq/rustls (Android-safe, no system TLS or git binary needed on device).

use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Cap on the downloaded archive (github tarballs and zip URLs).
pub const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
/// Cap on the total extracted size.
pub const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;
/// Cap on a single extracted file (zip path; tar is covered by the total cap).
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Downloaded bytes for a URL (injected: ureq in the hub, fixtures in tests).
pub type HttpGet = dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync;

pub fn http_get_ureq(url: &str) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("User-Agent", "reev-plugin-installer")
        .set("Accept", "application/octet-stream, application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| format!("download failed for {url}: {e}"))?;
    let mut r = resp.into_reader().take(MAX_ARCHIVE_BYTES.saturating_add(1));
    let mut buf = Vec::new();
    r.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if buf.len() as u64 > MAX_ARCHIVE_BYTES {
        return Err(format!("archive exceeds {MAX_ARCHIVE_BYTES} bytes"));
    }
    Ok(buf)
}

fn extract_tgz(archive: &[u8], target: &Path) -> Result<u64, String> {
    crate::archive::extract(archive, target, MAX_EXTRACTED_BYTES).map_err(|e| match e {
        crate::archive::ExtractError::SizeLimit { actual, max } => format!("archive extracts beyond {max} bytes ({actual})"),
        crate::archive::ExtractError::Other(m) => m,
    })
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Resolve a github ref to a pinned commit sha (`{sha}` from the commits API).
fn resolve_github_sha(http: &HttpGet, repo: &str, git_ref: Option<&str>) -> Result<String, String> {
    if let Some(r) = git_ref {
        if is_sha(r) {
            return Ok(r.to_string());
        }
    }
    let r = git_ref.unwrap_or("HEAD");
    let url = format!("https://api.github.com/repos/{repo}/commits/{r}");
    let body = http(&url)?;
    let v: Value = serde_json::from_slice(&body).map_err(|e| format!("github ref resolution failed: {e}"))?;
    v.get("sha").and_then(|s| s.as_str()).filter(|s| is_sha(s)).map(String::from)
        .ok_or_else(|| format!("github ref resolution returned no sha for {repo}@{r}"))
}

/// github.com URL (`https://github.com/owner/repo[.git][/tree/...]`) -> `owner/repo`.
fn github_repo_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://github.com/").or_else(|| url.strip_prefix("http://github.com/"))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut it = rest.split('/');
    let (o, r) = (it.next()?, it.next()?);
    if o.is_empty() || r.is_empty() { return None }
    Some(format!("{o}/{r}"))
}

/// Extract a zip into `target` with zip-slip protection and size caps. Returns extracted bytes.
fn extract_zip(archive: &[u8], target: &Path) -> Result<u64, String> {
    let cursor = std::io::Cursor::new(archive);
    let mut zip = zip::ZipArchive::new(cursor).map_err(|e| format!("invalid zip archive: {e}"))?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name().map(|p| p.to_string_lossy().to_string()) else {
            return Err(format!("unsafe zip path at index {i}"));
        };
        let rel = crate::archive::normalize_rel(&name).map_err(|e| format!("unsafe zip path {name}: {e}"))?;
        if f.size() > MAX_FILE_BYTES {
            return Err(format!("zip entry exceeds {MAX_FILE_BYTES} bytes: {rel}"));
        }
        total = total.saturating_add(f.size());
        if total > MAX_EXTRACTED_BYTES {
            return Err(format!("archive extracts beyond {MAX_EXTRACTED_BYTES} bytes"));
        }
        let dest = crate::archive::resolve_within(target, &rel)?;
        if f.is_dir() {
            fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = dest.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
            let mut out = fs::File::create(&dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut (&mut f).take(MAX_FILE_BYTES), &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(total)
}

/// A staged plugin tree plus its provenance report.
#[derive(Debug)]
pub struct Staged {
    pub dir: PathBuf,
    pub method: String,
    pub resolved_sha: Option<String>,
    pub bytes: u64,
}

/// Download and stage a remote plugin source into `staging_parent` (same filesystem as the
/// final install root so the registry's atomic rename applies). `staging_parent` must exist.
pub fn stage_from_source(source: &Value, staging_parent: &Path, http: &HttpGet) -> Result<Staged, String> {
    let obj = source.as_object().ok_or("plugin source must be an object")?;
    let kind = obj.get("source").and_then(|s| s.as_str()).ok_or("plugin source.kind")?;
    let tmp = staging_parent.join(format!(".dl-{}", uuid()));
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let run = (|| -> Result<Staged, String> {
        match kind {
            "github" | "git-subdir" => {
                let repo = obj.get("repo").and_then(|r| r.as_str()).map(String::from)
                    .or_else(|| obj.get("url").and_then(|u| u.as_str()).and_then(github_repo_of))
                    .ok_or("github source.repo")?;
                let sha = resolve_github_sha(http, &repo, obj.get("ref").and_then(|r| r.as_str()))?;
                let tar = http(&format!("https://codeload.github.com/{repo}/tar.gz/{sha}"))?;
                let full = tmp.join("tree");
                let bytes = extract_tgz(&tar, &full)?;
                let root = single_root(&full)?;
                let dir = if kind == "git-subdir" {
                    let sub = obj.get("path").or_else(|| obj.get("subdir")).and_then(|p| p.as_str()).ok_or("git-subdir source.path")?;
                    crate::archive::resolve_within(&root, sub)?
                } else {
                    root
                };
                Ok(Staged { dir: dir, method: "github-archive".into(), resolved_sha: Some(sha), bytes })
            }
            "git" => {
                // Desktop fallback only: the Android hub has no git binary.
                let url = obj.get("url").and_then(|u| u.as_str()).ok_or("git source.url")?;
                if let Some(repo) = github_repo_of(url) {
                    let sha = resolve_github_sha(http, &repo, obj.get("ref").and_then(|r| r.as_str()))?;
                    let tar = http(&format!("https://codeload.github.com/{repo}/tar.gz/{sha}"))?;
                    let full = tmp.join("tree");
                    let bytes = extract_tgz(&tar, &full)?;
                    return Ok(Staged { dir: single_root(&full)?, method: "github-archive".into(), resolved_sha: Some(sha), bytes });
                }
                let dir = tmp.join("clone");
                let mut cmd = std::process::Command::new("git");
                cmd.arg("clone").arg("--depth").arg("1");
                if let Some(r) = obj.get("ref").and_then(|r| r.as_str()) {
                    cmd.arg("--branch").arg(r);
                }
                let out = cmd.arg(url).arg(&dir).output().map_err(|e| format!("git CLI unavailable: {e}"))?;
                if !out.status.success() {
                    return Err(format!("git clone failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
                }
                let sha = std::process::Command::new("git").arg("-C").arg(&dir).args(["rev-parse", "HEAD"]).output().ok()
                    .and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_string()).filter(|s| is_sha(s));
                let _ = fs::remove_dir_all(dir.join(".git"));
                Ok(Staged { dir, method: "git-clone".into(), resolved_sha: sha, bytes: 0 })
            }
            "url" => {
                let url = obj.get("url").and_then(|u| u.as_str()).ok_or("url source.url")?;
                let body = http(url)?;
                let full = tmp.join("tree");
                let bytes = if url.ends_with(".zip") || body.starts_with(b"PK\x03\x04") {
                    extract_zip(&body, &full)?
                } else {
                    extract_tgz(&body, &full)?
                };
                Ok(Staged { dir: single_root(&full)?, method: "zip-url".into(), resolved_sha: None, bytes })
            }
            other => Err(format!("source kind {other} is not supported by the archive installer")),
        }
    })();
    if run.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    run
}

/// The single top-level directory of an extracted archive (github tarballs wrap the tree in
/// `<repo>-<sha>/`); returns the dir itself when the archive already holds files at its root.
fn single_root(dir: &Path) -> Result<PathBuf, String> {
    let entries: Vec<_> = fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().collect();
    if entries.len() == 1 && entries[0].path().is_dir() {
        Ok(entries[0].path())
    } else {
        Ok(dir.to_path_buf())
    }
}

fn uuid() -> String {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicU64, Ordering};
    static CTR: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha256::new();
    h.update(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos().to_le_bytes()).unwrap_or([0; 16]));
    h.update(std::process::id().to_le_bytes());
    h.update(CTR.fetch_add(1, Ordering::SeqCst).to_le_bytes());
    let d = h.finalize();
    d[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// Report fields merged into the registry record by the caller.
pub fn report_json(staged: &Staged) -> Value {
    json!({"method": staged.method, "resolvedSha": staged.resolved_sha, "archiveBytes": staged.bytes})
}

/// Atomic directory install: stage -> rename over a backup, rollback on failure.
pub fn atomic_replace(staged: &Path, dest: &Path) -> Result<(), String> {
    if let Some(p) = dest.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    let backup = dest.with_extension(format!("bak-{}", uuid()));
    let had = dest.exists();
    if had {
        fs::rename(dest, &backup).map_err(|e| e.to_string())?;
    }
    match fs::rename(staged, dest) {
        Ok(()) => {
            if had { let _ = fs::remove_dir_all(&backup); }
            Ok(())
        }
        Err(e) => {
            if had { let _ = fs::rename(&backup, dest); }
            Err(e.to_string())
        }
    }
}
