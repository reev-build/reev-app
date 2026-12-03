//! `onboarding-record` channel: port of the original
//! `onboarding/onboardingRecordService.ts`. Device-level record at
//! `{dataBaseDir}/.zcode/v2/onboarding-record.json` (v2 schema, v1 read-compat),
//! serialized writes, atomic rename, per-userId replace semantics.
//!
//! Hub deviation: the original injects `loadUserId` (oauth credential repo) and
//! `hasExistingLocalTask` (task runtime). Neither exists in the hub yet, so
//! userId resolves to null (anonymous) and hasExistingLocalTask to false.
//! Wire them to the settings/runtime siblings when those land.
use super::{svc_err, Service, SvcResult};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

fn oerr(msg: String) -> (String, String) {
    svc_err("fault.onboardingRecord.failed", &msg)
}

const OCCUPATIONS: &[&str] = &[
    "office", "developer", "independent", "infrastructure", "product", "design", "student",
    "creator", "operations", "marketing", "finance", "accounting", "legal", "other",
];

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

fn record_file() -> Result<PathBuf, String> {
    Ok(data_base_dir()?
        .join(".zcode")
        .join("v2")
        .join("onboarding-record.json"))
}

/// Original `readRecordFile`: missing OR corrupt both read as null.
fn read_record_file(path: &PathBuf) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    let mut v: Value = serde_json::from_str(&raw).ok()?;
    if v.get("version").and_then(Value::as_u64) == Some(1) {
        // v1 read-compat: append empty decisions, treat as v2.
        v["version"] = json!(2);
        v["decisions"] = json!([]);
    }
    if v.get("version").and_then(Value::as_u64) != Some(2)
        || v.get("deviceMid").and_then(Value::as_str).is_none()
        || v.get("entries").and_then(Value::as_array).is_none()
        || v.get("decisions").and_then(Value::as_array).is_none()
    {
        return None;
    }
    Some(v)
}

fn atomic_write(path: &PathBuf, v: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

fn new_file(device_mid: &str) -> Value {
    json!({"version": 2, "deviceMid": device_mid, "entries": [], "decisions": []})
}

/// Hub stand-in for the injected `loadUserId`: no credential repo yet.
fn load_user_id() -> Option<String> {
    None
}

fn has_identity_record(file: &Value, user_id: Option<&str>) -> bool {
    let matches = |e: &Value| e.get("userId").and_then(Value::as_str) == user_id;
    file["entries"].as_array().map(|a| a.iter().any(matches)).unwrap_or(false)
        || file["decisions"].as_array().map(|a| a.iter().any(matches)).unwrap_or(false)
}

fn now_iso() -> String {
    // ISO-8601 UTC, matching the original's new Date().toISOString().
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil date from days since epoch (Howard Hinnant's algorithm).
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}.000Z")
}

pub struct OnboardingRecordService {
    write_lock: Mutex<()>,
}

impl Default for OnboardingRecordService {
    fn default() -> Self {
        Self::new()
    }
}

impl OnboardingRecordService {
    pub fn new() -> Self {
        Self {
            write_lock: Mutex::new(()),
        }
    }
}

impl Service for OnboardingRecordService {
    fn channel(&self) -> &'static str {
        "onboarding-record"
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "appendRecord",
            "shouldOnboard",
            "dismissOnboarding",
            "claimAnonymousRecord",
            "getLatestEntry",
            "syncSettingsFromRecord",
            "updateRecordPreferences",
            "getRecords",
            "clearRecords",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        (|| -> Result<Value, String> {
            let path = record_file()?;
            let user_id = load_user_id();
            match cmd {
                "appendRecord" => {
                    let o = p.as_object().ok_or("params")?;
                    let device_mid = o.get("deviceMid").and_then(Value::as_str).ok_or("deviceMid")?;
                    let entry = o.get("entry").cloned().ok_or("entry")?;
                    let _guard = crate::lock_recover(&self.write_lock);
                    let mut file = read_record_file(&path).unwrap_or_else(|| new_file(device_mid));
                    // deviceMid in the file is authoritative once written.
                    let mut record: Map<String, Value> = Map::new();
                    record.insert("userId".into(), json!(user_id));
                    if let Some(obj) = entry.as_object() {
                        for (k, v) in obj {
                            record.insert(k.clone(), v.clone());
                        }
                    }
                    record.insert("uploadState".into(), json!("pending"));
                    let entries = file["entries"].as_array_mut().ok_or("entries")?;
                    match entries
                        .iter()
                        .position(|e| e.get("userId").and_then(Value::as_str) == user_id.as_deref())
                    {
                        Some(i) => entries[i] = Value::Object(record),
                        None => entries.push(Value::Object(record)),
                    }
                    let decisions = file["decisions"].as_array_mut().ok_or("decisions")?;
                    decisions.retain(|d| d.get("userId").and_then(Value::as_str) != user_id.as_deref());
                    atomic_write(&path, &file)?;
                    Ok(Value::Null)
                }
                "shouldOnboard" => {
                    let o = p.as_object().ok_or("params")?;
                    let device_mid = o.get("deviceMid").and_then(Value::as_str).ok_or("deviceMid")?;
                    if let Some(file) = read_record_file(&path) {
                        if has_identity_record(&file, user_id.as_deref()) {
                            return Ok(json!(false));
                        }
                    }
                    // Hub stand-in: no task runtime -> no existing local tasks.
                    let has_existing_local_task = false;
                    if !has_existing_local_task {
                        return Ok(json!(true));
                    }
                    let _ = device_mid;
                    Ok(json!(false))
                }
                "dismissOnboarding" => {
                    let o = p.as_object().ok_or("params")?;
                    let device_mid = o.get("deviceMid").and_then(Value::as_str).ok_or("deviceMid")?;
                    let _guard = crate::lock_recover(&self.write_lock);
                    let mut file = read_record_file(&path).unwrap_or_else(|| new_file(device_mid));
                    if file["entries"]
                        .as_array()
                        .map(|a| a.iter().any(|e| e.get("userId").and_then(Value::as_str) == user_id.as_deref()))
                        .unwrap_or(false)
                    {
                        return Ok(Value::Null);
                    }
                    let decision = json!({
                        "userId": user_id,
                        "status": "dismissed",
                        "reason": "user_closed",
                        "decidedAt": now_iso(),
                    });
                    let decisions = file["decisions"].as_array_mut().ok_or("decisions")?;
                    match decisions
                        .iter()
                        .position(|d| d.get("userId").and_then(Value::as_str) == user_id.as_deref())
                    {
                        Some(i) => decisions[i] = decision,
                        None => decisions.push(decision),
                    }
                    atomic_write(&path, &file)?;
                    Ok(Value::Null)
                }
                "claimAnonymousRecord" => {
                    let Some(uid) = user_id else {
                        return Ok(Value::Null); // anonymous: idempotent no-op
                    };
                    let _guard = crate::lock_recover(&self.write_lock);
                    let Some(mut file) = read_record_file(&path) else {
                        return Ok(Value::Null);
                    };
                    if has_identity_record(&file, Some(&uid)) {
                        return Ok(Value::Null);
                    }
                    // Claim the last anonymous entry, else the last anonymous decision.
                    if let Some(entries) = file["entries"].as_array_mut() {
                        if let Some(e) = entries
                            .iter_mut()
                            .rev()
                            .find(|e| e.get("userId").map_or(true, |u| u.is_null()))
                        {
                            e["userId"] = json!(uid);
                            atomic_write(&path, &file)?;
                            return Ok(Value::Null);
                        }
                    }
                    if let Some(decisions) = file["decisions"].as_array_mut() {
                        if let Some(d) = decisions
                            .iter_mut()
                            .rev()
                            .find(|d| d.get("userId").map_or(true, |u| u.is_null()))
                        {
                            d["userId"] = json!(uid);
                            atomic_write(&path, &file)?;
                        }
                    }
                    Ok(Value::Null)
                }
                "getLatestEntry" => {
                    let Some(file) = read_record_file(&path) else {
                        return Ok(json!(Value::Null));
                    };
                    let latest = file["entries"]
                        .as_array()
                        .and_then(|a| {
                            a.iter()
                                .filter(|e| e.get("userId").and_then(Value::as_str) == user_id.as_deref())
                                .next_back()
                                .cloned()
                        });
                    Ok(json!(latest))
                }
                "syncSettingsFromRecord" => {
                    let Some(file) = read_record_file(&path) else {
                        return Ok(json!(Value::Null));
                    };
                    let latest = file["entries"].as_array().and_then(|a| {
                        a.iter()
                            .filter(|e| e.get("userId").and_then(Value::as_str) == user_id.as_deref())
                            .next_back()
                            .cloned()
                    });
                    let Some(latest) = latest else {
                        return Ok(json!(Value::Null));
                    };
                    // Unknown occupation narrows to "other" (original enum safeParse).
                    let occupation = latest
                        .get("occupation")
                        .and_then(Value::as_str)
                        .filter(|o| OCCUPATIONS.contains(o))
                        .unwrap_or("other");
                    Ok(json!({
                        "onboardingOccupation": occupation,
                        "proactiveSuggestionsEnabled": latest.get("proactiveSuggestionsEnabled").and_then(Value::as_bool).unwrap_or(false),
                        "memoryEnabled": latest.get("memoryEnabled").and_then(Value::as_bool).unwrap_or(false),
                    }))
                }
                "updateRecordPreferences" => {
                    let o = p.as_object().ok_or("params")?;
                    let patch = o.get("patch").cloned().unwrap_or(p.clone());
                    let _guard = crate::lock_recover(&self.write_lock);
                    let Some(mut file) = read_record_file(&path) else {
                        return Ok(Value::Null);
                    };
                    let entries = file["entries"].as_array_mut().ok_or("entries")?;
                    let Some(entry) = entries
                        .iter_mut()
                        .rev()
                        .find(|e| e.get("userId").and_then(Value::as_str) == user_id.as_deref())
                    else {
                        return Ok(Value::Null);
                    };
                    for key in ["memoryEnabled", "proactiveSuggestionsEnabled"] {
                        if let Some(v) = patch.get(key) {
                            entry[key] = v.clone();
                        }
                    }
                    atomic_write(&path, &file)?;
                    Ok(Value::Null)
                }
                "getRecords" => Ok(json!(read_record_file(&path))),
                "clearRecords" => {
                    let _guard = crate::lock_recover(&self.write_lock);
                    let _ = fs::remove_file(&path);
                    Ok(Value::Null)
                }
                _ => Err(format!("unknown command {cmd}")),
            }
        })()
        .map_err(oerr)
    }
}
