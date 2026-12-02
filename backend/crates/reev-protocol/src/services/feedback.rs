//! `feedback` channel: local subset of the original `feedback/feedbackService.ts`.
//! Server-coupled operations (create/list/get/comment/upload*) need the feedback
//! HTTP endpoint plus JWT from the credential store; they return "not available"
//! until the settings/credential wiring lands (same pattern as
//! git/generateCommitMessage).
//!
//! Local commands ported in full: `getDeviceSnapshot`, `prepareCompactLogArchive`
//! (the whitelisted, budgeted, today-only diagnostic zip with redaction),
//! `cleanupPreparedLogArchive`, `revealLogArchive` (no desktop shell -> no-op,
//! matching the original's missing-revealPath branch).
//!
//! Redaction is a full port of the original shared/feedbackPrivacy.ts
//! (see feedback_privacy.rs); isToday uses UTC day (no tz database in the hub).
use super::{svc_err, Service, SvcResult};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const COMPACT_TOTAL_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 4;
const MAX_VISITED: usize = 2000;

fn ferr(msg: String) -> (String, String) {
    svc_err("fault.feedback.failed", &msg)
}
fn unavailable(cmd: &str) -> (String, String) {
    svc_err(
        "fault.feedback.unavailable",
        &format!("feedback/{cmd} requires the feedback server endpoint and credentials; not available in the hub yet"),
    )
}

fn data_base_dir() -> Result<PathBuf, String> {
    if let Some(v) = std::env::var_os("ZCODE_DATA_BASE_DIR") {
        let v = PathBuf::from(v);
        if !v.as_os_str().is_empty() {
            return Ok(v);
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "Home directory is unavailable.".to_string())
}

fn app_config_dir() -> Result<PathBuf, String> {
    Ok(data_base_dir()?.join(".zcode").join("v2"))
}

fn feedback_log_archive_dir() -> Result<PathBuf, String> {
    Ok(data_base_dir()?
        .join(".zcode")
        .join("feedback")
        .join("logs"))
}

fn os_release() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "unknown".into())
}

fn device_snapshot() -> Value {
    let (os_type, platform) = match std::env::consts::OS {
        "linux" => ("Linux", "linux"),
        "macos" => ("Darwin", "darwin"),
        "windows" => ("Windows_NT", "win32"),
        "android" => ("Linux", "android"),
        other => (other, other),
    };
    let release = os_release();
    json!({
        "appVersion": env!("CARGO_PKG_VERSION"),
        "buildCommitId": option_env!("REEV_GIT_COMMIT").unwrap_or("unknown"),
        "buildTime": option_env!("REEV_BUILD_TIME").unwrap_or("unknown"),
        "nodeVersion": Value::Null,
        "osType": os_type,
        "osPlatform": platform,
        "osRelease": release,
        "osVersion": release,
        "osArch": std::env::consts::ARCH,
    })
}

/// Redaction: full port of the original shared/feedbackPrivacy.ts in
/// `feedback_privacy.rs` (diagnostic mode).
fn redact(text: &str) -> String {
    super::feedback_privacy::redact_feedback_text(text, true)
}

/// Original `isToday`: mtime within the local calendar day.
fn is_today(mtime: std::time::SystemTime) -> bool {
    let now = std::time::SystemTime::now();
    let Ok(now_d) = now.duration_since(std::time::UNIX_EPOCH) else {
        return false;
    };
    let Ok(m_d) = mtime.duration_since(std::time::UNIX_EPOCH) else {
        return false;
    };
    // Local day boundary approximation: same UTC day. The original uses local
    // time; UTC-day is the documented deviation for the hub (no tz database).
    now_d.as_secs() / 86400 == m_d.as_secs() / 86400
}

fn log_name_matches(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.ends_with(".jsonl") || lower.ends_with(".ndjson") {
        return true;
    }
    if lower.ends_with(".log") {
        return true;
    }
    // .log.<digits> (rotated)
    if let Some(pos) = lower.rfind(".log.") {
        return lower[pos + 5..].chars().all(|c| c.is_ascii_digit()) && lower.len() > pos + 5;
    }
    false
}

fn prepare_compact_log_archive(full: bool) -> Result<Value, String> {
    let source_dir = app_config_dir()?.join("logs");
    let output_root = feedback_log_archive_dir()?;
    fs::create_dir_all(&output_root).map_err(|e| e.to_string())?;
    let output_dir = output_root.join(format!(
        "archive-{}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
    let zip_path = output_dir.join("zcode-diagnostic-logs.zip");

    let budget = if full { MAX_TOTAL_BYTES } else { COMPACT_TOTAL_BYTES };
    let mut entries: Vec<(String, Vec<u8>)> = vec![];
    let mut skipped: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    let mut total_bytes: u64 = 0;
    let mut visited: usize = 0;

    fn walk(
        dir: &Path,
        prefix: &str,
        depth: usize,
        visited: &mut usize,
        budget: u64,
        total_bytes: &mut u64,
        entries: &mut Vec<(String, Vec<u8>)>,
        skipped: &mut std::collections::BTreeMap<String, u64>,
    ) {
        if depth > MAX_DEPTH || *visited >= MAX_VISITED {
            return;
        }
        let mut names: Vec<_> = match fs::read_dir(dir) {
            Ok(r) => r.filter_map(|e| e.ok()).collect(),
            Err(_) => return,
        };
        names.sort_by_key(|e| e.file_name());
        for entry in names {
            *visited += 1;
            if *visited > MAX_VISITED {
                return;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let archive_name = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let path = entry.path();
            if ft.is_dir() {
                walk(&path, &archive_name, depth + 1, visited, budget, total_bytes, entries, skipped);
                continue;
            }
            if !ft.is_file() || !log_name_matches(&name) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                *skipped.entry("metadata-policy".into()).or_default() += 1;
                continue;
            };
            #[cfg(unix)]
            let nlink_ok = {
                use std::os::unix::fs::MetadataExt;
                meta.nlink() == 1
            };
            #[cfg(not(unix))]
            let nlink_ok = true;
            if !meta.is_file()
                || !nlink_ok
                || meta.len() > MAX_FILE_BYTES
                || *total_bytes + meta.len() > budget
                || !is_today(meta.modified().unwrap_or(std::time::UNIX_EPOCH))
            {
                *skipped.entry("metadata-policy".into()).or_default() += 1;
                continue;
            }
            let Ok(data) = fs::read(&path) else {
                *skipped.entry("open-failed".into()).or_default() += 1;
                continue;
            };
            if data.len() as u64 != meta.len() {
                *skipped.entry("short-read".into()).or_default() += 1;
                continue;
            }
            let Ok(text) = String::from_utf8(data) else {
                *skipped.entry("unsupported-text".into()).or_default() += 1;
                continue;
            };
            let sanitized = redact(&text);
            let data = sanitized.into_bytes();
            if data.len() as u64 > MAX_FILE_BYTES || *total_bytes + data.len() as u64 > budget {
                *skipped.entry("redacted-size-limit".into()).or_default() += 1;
                continue;
            }
            *total_bytes += (meta.len()).max(data.len() as u64);
            entries.push((archive_name, data));
        }
    }

    if source_dir.is_dir() {
        walk(
            &source_dir,
            "logs",
            0,
            &mut visited,
            budget,
            &mut total_bytes,
            &mut entries,
            &mut skipped,
        );
    }

    let result = (|| -> Result<u64, String> {
        let file = fs::File::create(&zip_path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
        }
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in &entries {
            zip.start_file(name, options).map_err(|e| e.to_string())?;
            zip.write_all(data).map_err(|e| e.to_string())?;
        }
        let skipped_total: u64 = skipped.values().sum();
        let about = format!(
            "ZCode diagnostic logs\ntimestamp: {}\nappVersion: {}\ncommit: {}\nos: {} {} ({})\nincludedLogFiles: {}\nskippedLogFiles: {}\nskippedLogFilesByReason: {}\nScope: diagnostic text log files modified today (UTC day in the hub port), credentials redacted.\n",
            // RFC3339-ish UTC stamp.
            {
                let secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                format!("{}s since epoch", secs)
            },
            env!("CARGO_PKG_VERSION"),
            option_env!("REEV_GIT_COMMIT").unwrap_or("unknown"),
            std::env::consts::OS,
            os_release(),
            std::env::consts::ARCH,
            entries.len(),
            skipped_total,
            serde_json::to_string(&skipped).unwrap_or_default(),
        );
        zip.start_file("about.txt", options).map_err(|e| e.to_string())?;
        zip.write_all(about.as_bytes()).map_err(|e| e.to_string())?;
        let file = zip.finish().map_err(|e| e.to_string())?;
        drop(file);
        Ok(fs::metadata(&zip_path).map_err(|e| e.to_string())?.len())
    })();
    match result {
        Ok(size) => Ok(json!({
            "path": zip_path.to_string_lossy(),
            "size": size,
        })),
        Err(e) => {
            let _ = fs::remove_dir_all(&output_dir);
            Err(e)
        }
    }
}

pub struct FeedbackService;

impl Default for FeedbackService {
    fn default() -> Self {
        Self::new()
    }
}

impl FeedbackService {
    pub fn new() -> Self {
        Self
    }
}

impl Service for FeedbackService {
    fn channel(&self) -> &'static str {
        "feedback"
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "create",
            "cancelCreate",
            "list",
            "get",
            "comment",
            "uploadAttachment",
            "uploadAttachmentWithProgress",
            "cancelUpload",
            "uploadAttachmentData",
            "attachLogsFromExport",
            "getDeviceSnapshot",
            "prepareCompactLogArchive",
            "cleanupPreparedLogArchive",
            "revealLogArchive",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match cmd {
            "getDeviceSnapshot" => Ok(device_snapshot()),
            "prepareCompactLogArchive" => {
                let full = p
                    .as_object()
                    .and_then(|o| o.get("full"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                prepare_compact_log_archive(full).map_err(ferr)
            }
            "cleanupPreparedLogArchive" => (|| -> Result<Value, String> {
                let o = p.as_object().ok_or("params")?;
                let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
                // Original: rm the archive's containing temp dir, force.
                if let Some(parent) = Path::new(path).parent() {
                    let _ = fs::remove_dir_all(parent);
                }
                Ok(Value::Null)
            })()
            .map_err(ferr),
            // No desktop shell in the hub: no-op, matching the original's
            // missing-revealPath branch.
            "revealLogArchive" => Ok(Value::Null),
            "create" | "cancelCreate" | "list" | "get" | "comment" | "uploadAttachment"
            | "uploadAttachmentWithProgress" | "cancelUpload" | "uploadAttachmentData"
            | "attachLogsFromExport" => Err(unavailable(cmd)),
            _ => Err(ferr(format!("unknown command {cmd}"))),
        }
    }
}
