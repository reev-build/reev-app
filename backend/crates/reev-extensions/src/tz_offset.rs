//! Device UTC offset published by the app shell (ReevTzOffset.kt) at `.zcode/tz_offset.json`.
//! Rust has no tz database on purpose; the shell owns zone rules and DST transitions.
//!
//! File shape: {"v":1,"zone":"Africa/Cairo","writtenAtMs":N,"offsetMin":120,
//!              "transitions":[{"atMs":N,"offsetMin":180}, ... up to 12 upcoming DST changes]}
//! Reader rule (app-shell contract): the offset at time T is the offsetMin of the LAST
//! transition with atMs <= T, else the top-level offsetMin. A missing or unparseable file means
//! "unknown": the caller must refuse to schedule, never fall back to UTC.
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Path of the shell-published offset file for a `.zcode` dir.
pub fn path_for(zcode_dir: &Path) -> PathBuf {
    zcode_dir.join("tz_offset.json")
}

/// The sentence a scheduling path shows when the offset cannot be read: what is unavailable, that
/// nothing was scheduled, and the reader's own diagnostic after it. The scheduling port and the
/// Doctor probe both call this, so the probe cannot disagree with what the model is told, and there
/// is one place to change the wording.
pub fn schedule_refusal(detail: &str) -> String {
    format!(
        "Scheduling is unavailable because the app could not read the device timezone, so nothing was scheduled. Diagnostic: {detail}"
    )
}

/// Offset (minutes east of UTC) at `now_ms`, read fresh from the file on every call.
pub fn live_offset_min(zcode_dir: &Path, now_ms: i64) -> Result<i64, String> {
    let p = path_for(zcode_dir);
    // Every one of these says three things, because the reader is the only place that knows them:
    // the file, the range a valid offset can hold, and that scheduling refuses until it is fixed.
    // They also say the file is read per call, so nobody reads a refusal as "restart the app" -
    // that was the old behaviour and it is the wrong repair now.
    const RANGE: &str = "-840..=840 minutes (UTC-14:00 to UTC+14:00)";
    let text = std::fs::read_to_string(&p).map_err(|e| {
        format!(
            "device timezone unknown: {} ({e}); scheduling refuses until this file is readable and holds an offsetMin in {}, and it is read on every call, so a corrected file needs no restart",
            p.display(),
            RANGE
        )
    })?;
    let v: Value = serde_json::from_str(&text).map_err(|e| {
        format!(
            "device timezone file {} is unparseable ({e}); scheduling refuses until it holds JSON with an offsetMin in {}, and it is read on every call, so a corrected file needs no restart",
            p.display(),
            RANGE
        )
    })?;
    let base = v["offsetMin"].as_i64().ok_or_else(|| {
        format!(
            "device timezone file {} has no offsetMin; scheduling refuses until it holds one in {}, and it is read on every call, so a corrected file needs no restart",
            p.display(),
            RANGE
        )
    })?;
    let mut off = base;
    let mut best = i64::MIN;
    if let Some(ts) = v["transitions"].as_array() {
        for t in ts {
            if let (Some(at), Some(o)) = (t["atMs"].as_i64(), t["offsetMin"].as_i64()) {
                if at <= now_ms && at > best {
                    best = at;
                    off = o;
                }
            }
        }
    }
    if !(-840..=840).contains(&off) {
        return Err(format!(
            "device timezone file {} has offset {off}, outside {}; scheduling refuses until it is corrected, and the file is read on every call, so a corrected file needs no restart",
            p.display(),
            RANGE
        ));
    }
    Ok(off)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(zcode: &Path, body: &str) {
        std::fs::write(zcode.join("tz_offset.json"), body).unwrap();
    }

    #[test]
    fn reads_base_offset_and_picks_last_past_transition() {
        let d = tempfile::tempdir().unwrap();
        let z = d.path().to_path_buf();
        write(&z, r#"{"v":1,"zone":"Africa/Cairo","offsetMin":120,"transitions":[{"atMs":1000,"offsetMin":180},{"atMs":2000,"offsetMin":120}]}"#);
        assert_eq!(live_offset_min(&z, 500).unwrap(), 120); // before any transition
        assert_eq!(live_offset_min(&z, 1500).unwrap(), 180); // first transition applies
        assert_eq!(live_offset_min(&z, 3000).unwrap(), 120); // last past transition wins
    }

    #[test]
    fn missing_or_broken_file_is_an_error_never_utc() {
        let d = tempfile::tempdir().unwrap();
        let z = d.path().to_path_buf();
        assert!(live_offset_min(&z, 0).is_err());
        write(&z, "not json");
        assert!(live_offset_min(&z, 0).is_err());
        write(&z, r#"{"v":1,"offsetMin":9999}"#);
        assert!(live_offset_min(&z, 0).is_err());
    }
}
