//! Fail-open state reads: a corrupt state file must never brick app start.
//!
//! The start path opens several JSON state files; a file left behind by an older build (schema
//! drift, truncated write) used to fail the open and take the whole hub down with it
//! (`ok:false`, a dead socket, "Could not load workspaces" on the phone). The pattern: parse
//! errors quarantine the file to `<name>.bak` (recoverable, nothing is deleted) and the caller
//! runs on defaults with a loud note for the hub log. Missing files are defaults, silently.
//! Other IO errors (permissions, unreadable dirs) still fail — they are not schema problems and
//! the same error would break the next write anyway.
//!
//! Applied at start-blocking opens only. Runtime reloads keep their strict read so a transient
//! bad write keeps the last good snapshot instead of resetting state.
use serde::de::DeserializeOwned;
use std::path::Path;

/// Read `path` as JSON, failing open on a corrupt file: the bad file is renamed to
/// `<name>.bak` and the default is returned with a human-readable note describing exactly what
/// was quarantined and where it went. `(T, None)` on success or a missing file.
pub fn read_json_fail_open<T: DeserializeOwned + Default>(path: &Path, what: &str) -> std::io::Result<(T, Option<String>)> {
    let raw = match std::fs::read_to_string(path) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((T::default(), None)),
        Err(e) => return Err(e),
    };
    match serde_json::from_str::<T>(&raw) {
        Ok(v) => Ok((v, None)),
        Err(e) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "state".into());
            let bak = path.with_file_name(format!("{name}.bak"));
            let note = match std::fs::rename(path, &bak) {
                Ok(()) => format!(
                    "{what}: corrupt state file quarantined to {} (parse error: {e}); running on defaults. The original is preserved at that path for manual recovery.",
                    bak.display()
                ),
                Err(re) => format!(
                    "{what}: corrupt state file at {} (parse error: {e}); quarantine rename failed ({re}), running on defaults. The original is still at that path.",
                    path.display()
                ),
            };
            Ok((T::default(), Some(note)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("quar-{}-{}", tag, std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn corrupt_file_is_quarantined_and_defaults_returned() {
        let d = tmp("corrupt");
        let f = d.join("state.json");
        std::fs::write(&f, "{ not json !!!").unwrap();
        let (v, note): (BTreeMap<String, String>, _) = read_json_fail_open(&f, "test state").unwrap();
        assert!(v.is_empty());
        let note = note.expect("a quarantine note");
        assert!(note.contains("quarantined") && note.contains("test state"), "{note}");
        // the original is preserved, byte for byte, at <name>.bak
        assert_eq!(std::fs::read_to_string(d.join("state.json.bak")).unwrap(), "{ not json !!!");
        assert!(!f.exists(), "the corrupt file moved aside");
    }

    #[test]
    fn valid_and_missing_files_are_not_quarantine_events() {
        let d = tmp("valid");
        let f = d.join("state.json");
        std::fs::write(&f, "{\"a\": \"b\"}").unwrap();
        let (v, note): (BTreeMap<String, String>, _) = read_json_fail_open(&f, "test state").unwrap();
        assert_eq!(v.get("a").map(String::as_str), Some("b"));
        assert!(note.is_none() && f.exists());
        let (v, note): (BTreeMap<String, String>, _) = read_json_fail_open(&d.join("absent.json"), "test state").unwrap();
        assert!(v.is_empty() && note.is_none());
    }
}
