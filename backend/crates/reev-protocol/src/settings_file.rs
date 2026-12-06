//! One top-level integer in `<files>/agent/settings.json`, read and written the way the engine reads it.
//!
//! `permissionTimeoutSeconds` is how long an unanswered permission prompt waits before it auto-denies. The host
//! reads it through `permission_timeout_secs` below and hands it to the engine as
//! `EngineConfig::permission_timeout_fn`, which re-reads it at the start of every prompt, so a write here lands on
//! the next prompt instead of waiting for a restart. The read path existed with no writer, so the value was
//! whatever a hand-edited file said. This is the write path, and it is deliberately narrow:
//!
//! - it sets exactly one key and keeps every other root key byte-for-byte as it found it, because the same file
//!   also carries `hooks` (`inproc.rs:868`) and will carry more;
//! - it never builds the file from scratch: a file that exists but is not a JSON object is refused, not replaced,
//!   because replacing it would silently drop whatever else the user had in it;
//! - it refuses an out-of-range value with a fault that names the range and the value, rather than clamping. A
//!   clamp answers "ok" to a request it did not honour, which is the silent wrongness this file exists to avoid;
//! - it answers with what the file actually holds after the write, read back through the same rules the engine
//!   uses, so "stored 120" can never be confused with "nothing was stored and 120 is the default".
use serde_json::{json, Map, Value};
use std::path::Path;

pub const PERMISSION_TIMEOUT_KEY: &str = "permissionTimeoutSeconds";
/// The one default and the one range. The host's reader, the engine's live source and this file's route all take
/// them from here, so the row cannot disagree with the engine it configures.
pub const PERMISSION_TIMEOUT_DEFAULT_SECS: u64 = 120;
pub const PERMISSION_TIMEOUT_MIN_SECS: u64 = 30;
pub const PERMISSION_TIMEOUT_MAX_SECS: u64 = 3600;

/// The question switch, in the same file and by the same rules: `askUserQuestionAutoResolutionEnabled`.
pub const ASK_AUTO_RESOLUTION_KEY: &str = "askUserQuestionAutoResolutionEnabled";
/// The host schema's own default (`reev-services/src/settings.rs`), restated here so the route, the handshake and
/// the engine agree on one value without the engine reading the host schema at runtime.
pub const ASK_AUTO_RESOLUTION_DEFAULT: bool = true;

/// What the engine would use, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File,
    Default,
}

impl Source {
    pub fn as_str(&self) -> &'static str {
        match self {
            Source::File => "file",
            Source::Default => "default",
        }
    }
}

/// The value the engine will use for this file, plus where it came from and, when the file holds something
/// unusable, why. Never fails: an unreadable or corrupt file is the default with a named reason, which is exactly
/// what the engine does with it.
pub fn read_permission_timeout(path: &Path) -> Value {
    let mut out = json!({
        "key": PERMISSION_TIMEOUT_KEY,
        "seconds": PERMISSION_TIMEOUT_DEFAULT_SECS,
        "source": Source::Default.as_str(),
        // The same fact as `source`, spelled for the settings row: a default is an absence, not a decision the
        // person made, and the row words those two differently.
        "isDefault": true,
        "min": PERMISSION_TIMEOUT_MIN_SECS,
        "max": PERMISSION_TIMEOUT_MAX_SECS,
        "defaultSeconds": PERMISSION_TIMEOUT_DEFAULT_SECS,
    });
    let raw = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return out,
        Err(e) => {
            out["fault"] = json!("settings.unreadable");
            out["detail"] = json!(e.to_string());
            return out;
        }
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        out["fault"] = json!("settings.invalidJson");
        return out;
    };
    let Some(obj) = doc.as_object() else {
        out["fault"] = json!("settings.notAnObject");
        return out;
    };
    match obj.get(PERMISSION_TIMEOUT_KEY) {
        None => out,
        Some(v) => match usable_seconds(v) {
            Some(s) => {
                out["seconds"] = json!(s);
                out["source"] = json!(Source::File.as_str());
                out["isDefault"] = json!(false);
                out
            }
            None => {
                // Present but unusable: the engine logs a warning and uses the default, so this reports the same
                // value with the reason attached rather than pretending the file's value is in force.
                out["fault"] = json!("settings.permissionTimeout.unusable");
                out["given"] = v.clone();
                out
            }
        },
    }
}

/// The engine's rule: a JSON integer inside the range. A float, a string, a bool, 0, a negative and anything past
/// the ceiling are all unusable (`permission_timeout_secs` is the same rule for a caller holding the document).
fn usable_seconds(v: &Value) -> Option<u64> {
    let n = v.as_i64()?;
    let s = u64::try_from(n).ok()?;
    (PERMISSION_TIMEOUT_MIN_SECS..=PERMISSION_TIMEOUT_MAX_SECS).contains(&s).then_some(s)
}

/// The same rule applied to an already-parsed document: the value the engine should use, and whether the file
/// supplied it. For a caller that already has the document in hand (the Android host, which hands the number to
/// the engine); `read_permission_timeout` reports this value with the reason attached when the file is unusable.
pub fn permission_timeout_secs(doc: &Value) -> (u64, Source) {
    match doc.get(PERMISSION_TIMEOUT_KEY).and_then(usable_seconds) {
        Some(s) => (s, Source::File),
        None => (PERMISSION_TIMEOUT_DEFAULT_SECS, Source::Default),
    }
}

/// Set `permissionTimeoutSeconds` and keep every other root key.
///
/// Errors are `(status, body)` with a typed fault so the caller can render the reason instead of a generic 400:
/// 400 for a value this route refuses, 409 for a file it will not overwrite, 500 when the write itself fails.
pub fn write_permission_timeout(path: &Path, requested: &Value) -> Result<Value, (u16, Value)> {
    let Some(n) = requested.as_i64() else {
        return Err((
            400,
            json!({"ok": false, "fault": "settings.permissionTimeout.notAnInteger", "given": requested,
                   "min": PERMISSION_TIMEOUT_MIN_SECS, "max": PERMISSION_TIMEOUT_MAX_SECS}),
        ));
    };
    // An integer that is out of range is refused as out of range, including a negative one: calling it "not an
    // integer" when it plainly was would send the caller looking for the wrong problem.
    if n < PERMISSION_TIMEOUT_MIN_SECS as i64 || n > PERMISSION_TIMEOUT_MAX_SECS as i64 {
        return Err((
            400,
            json!({"ok": false, "fault": "settings.permissionTimeout.outOfRange", "given": n,
                   "min": PERMISSION_TIMEOUT_MIN_SECS, "max": PERMISSION_TIMEOUT_MAX_SECS,
                   "message": format!("{n} is outside {}..={}", PERMISSION_TIMEOUT_MIN_SECS, PERMISSION_TIMEOUT_MAX_SECS)}),
        ));
    }
    let seconds = n as u64;
    write_one_key(path, PERMISSION_TIMEOUT_KEY, json!(seconds))?;
    // Answer with what the file holds now, through the engine's own rules, not with what was asked for.
    let stored = read_permission_timeout(path);
    Ok(json!({
        "ok": stored["source"] == json!(Source::File.as_str()),
        "seconds": stored["seconds"],
        "source": stored["source"],
        "isDefault": stored["isDefault"],
        "min": PERMISSION_TIMEOUT_MIN_SECS,
        "max": PERMISSION_TIMEOUT_MAX_SECS,
        "defaultSeconds": PERMISSION_TIMEOUT_DEFAULT_SECS,
    }))
}

/// The one write path both settings use: set exactly one root key and keep every other one.
///
/// Errors are `(status, body)`: 409 for a file this code will not overwrite, 500 when the write itself fails. The
/// file belongs to the user and to the hooks reader, so a file that is valid JSON but not an object, or not JSON at
/// all, is refused rather than replaced.
fn write_one_key(path: &Path, key: &str, value: Value) -> Result<(), (u16, Value)> {
    let mut root: Map<String, Value> = match std::fs::read_to_string(path) {
        Ok(t) => match serde_json::from_str::<Value>(&t) {
            Ok(Value::Object(o)) => o,
            Ok(_) => {
                return Err((
                    409,
                    json!({"ok": false, "fault": "settings.notAnObject",
                           "message": "the settings file is valid JSON but not an object; refusing to replace it"}),
                ))
            }
            Err(e) => {
                return Err((
                    409,
                    json!({"ok": false, "fault": "settings.invalidJson",
                           "message": "the settings file is not valid JSON; refusing to replace it",
                           "detail": e.to_string()}),
                ))
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => {
            return Err((500, json!({"ok": false, "fault": "settings.unreadable", "detail": e.to_string()})))
        }
    };
    root.insert(key.into(), value);
    if let Some(dir) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            return Err((500, json!({"ok": false, "fault": "settings.unwritable", "detail": e.to_string()})));
        }
    }
    let body = format!("{}\n", serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_default());
    if let Err(e) = write_atomic(path, &body) {
        return Err((500, json!({"ok": false, "fault": "settings.unwritable", "detail": e.to_string()})));
    }
    Ok(())
}

/// The question switch's rule over an already-parsed document: a JSON boolean, default true. The engine's
/// session-start handshake and the route read it through here so they cannot disagree.
pub fn ask_auto_resolution_from_doc(doc: &Value) -> (bool, Source) {
    match doc.get(ASK_AUTO_RESOLUTION_KEY).and_then(Value::as_bool) {
        Some(b) => (b, Source::File),
        None => (ASK_AUTO_RESOLUTION_DEFAULT, Source::Default),
    }
}

/// What the engine would use for the question switch right now, where it came from, and why it was ignored.
pub fn read_ask_auto_resolution(path: &Path) -> Value {
    let mut out = json!({
        "key": ASK_AUTO_RESOLUTION_KEY,
        "enabled": ASK_AUTO_RESOLUTION_DEFAULT,
        "source": Source::Default.as_str(),
        "isDefault": true,
        "defaultEnabled": ASK_AUTO_RESOLUTION_DEFAULT,
    });
    let raw = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return out,
        Err(e) => {
            out["fault"] = json!("settings.unreadable");
            out["detail"] = json!(e.to_string());
            return out;
        }
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        out["fault"] = json!("settings.invalidJson");
        return out;
    };
    let Some(obj) = doc.as_object() else {
        out["fault"] = json!("settings.notAnObject");
        return out;
    };
    match obj.get(ASK_AUTO_RESOLUTION_KEY) {
        None => out,
        Some(v) => match v.as_bool() {
            Some(b) => {
                out["enabled"] = json!(b);
                out["source"] = json!(Source::File.as_str());
                out["isDefault"] = json!(false);
                out
            }
            None => {
                out["fault"] = json!("settings.askAutoResolution.unusable");
                out["given"] = v.clone();
                out
            }
        },
    }
}

/// Set the question switch and keep every other root key.
pub fn write_ask_auto_resolution(path: &Path, requested: &Value) -> Result<Value, (u16, Value)> {
    let Some(on) = requested.as_bool() else {
        return Err((
            400,
            json!({"ok": false, "fault": "settings.askAutoResolution.notABoolean", "given": requested}),
        ));
    };
    write_one_key(path, ASK_AUTO_RESOLUTION_KEY, json!(on))?;
    let stored = read_ask_auto_resolution(path);
    Ok(json!({
        "ok": stored["source"] == json!(Source::File.as_str()),
        "enabled": stored["enabled"],
        "source": stored["source"],
        "isDefault": stored["isDefault"],
        "defaultEnabled": ASK_AUTO_RESOLUTION_DEFAULT,
    }))
}

/// Write to a sibling temp file and rename over the target, so a reader never sees a half-written settings file
/// and a crash mid-write leaves the previous file intact.
fn write_atomic(path: &Path, body: &str) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("json.tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;
    f.write_all(body.as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> (tempfile::TempDir, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("agent").join("settings.json");
        (t, p)
    }

    #[test]
    fn the_question_switch_reads_writes_and_defaults() {
        let (_t, p) = tmp();
        let missing = read_ask_auto_resolution(&p);
        assert_eq!(missing["enabled"], json!(true), "the host schema's default is on");
        assert_eq!(missing["source"], json!("default"));
        assert_eq!(missing["isDefault"], json!(true));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, json!({"askUserQuestionAutoResolutionEnabled": false, "permissionTimeoutSeconds": 300}).to_string()).unwrap();
        let read = read_ask_auto_resolution(&p);
        assert_eq!(read["enabled"], json!(false));
        assert_eq!(read["source"], json!("file"));
        let written = write_ask_auto_resolution(&p, &json!(true)).unwrap();
        assert_eq!(written["enabled"], json!(true));
        assert_eq!(written["isDefault"], json!(false));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(after["permissionTimeoutSeconds"], json!(300), "the other setting in the same file is kept");
        assert_eq!(after["askUserQuestionAutoResolutionEnabled"], json!(true));
        let (status, body) = write_ask_auto_resolution(&p, &json!("true")).unwrap_err();
        assert_eq!(status, 400, "a string is refused, not coerced");
        assert_eq!(body["fault"], json!("settings.askAutoResolution.notABoolean"));
        std::fs::write(&p, json!({"askUserQuestionAutoResolutionEnabled": "yes"}).to_string()).unwrap();
        let bad = read_ask_auto_resolution(&p);
        assert_eq!(bad["enabled"], json!(true), "unusable reads as the default");
        assert_eq!(bad["fault"], json!("settings.askAutoResolution.unusable"));
    }

    #[test]
    fn the_handshake_rule_and_the_file_rule_are_one_rule() {
        // The engine's session-start handshake takes the value from `ask_auto_resolution_from_doc`; the route
        // reports it from `read_ask_auto_resolution`. They must never disagree, or the handshake would seed the
        // registry with a value the row does not show.
        for doc in [
            json!({}),
            json!({"askUserQuestionAutoResolutionEnabled": false}),
            json!({"askUserQuestionAutoResolutionEnabled": true}),
            json!({"askUserQuestionAutoResolutionEnabled": "false"}),
            json!({"permissionTimeoutSeconds": 300}),
        ] {
            let (_t, p) = tmp();
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, doc.to_string()).unwrap();
            let route = read_ask_auto_resolution(&p);
            let (enabled, source) = ask_auto_resolution_from_doc(&doc);
            assert_eq!(route["enabled"], json!(enabled), "same value for {doc}");
            assert_eq!(route["source"], json!(source.as_str()), "same provenance for {doc}");
        }
    }

    #[test]
    fn the_row_can_tell_a_default_from_a_decision() {
        // `source` is the fact; `isDefault` is the same fact in the shape the settings row reads. Both move
        // together, so a row cannot show 120 as a value the person chose when the file has no key at all.
        let (_t, p) = tmp();
        let missing = read_permission_timeout(&p);
        assert_eq!(missing["source"], json!("default"));
        assert_eq!(missing["isDefault"], json!(true));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, json!({"permissionTimeoutSeconds": 120}).to_string()).unwrap();
        let chosen = read_permission_timeout(&p);
        assert_eq!(chosen["source"], json!("file"), "120 written down is a decision, not the default");
        assert_eq!(chosen["isDefault"], json!(false));
        let written = write_permission_timeout(&p, &json!(240)).unwrap();
        assert_eq!(written["isDefault"], json!(false));
        assert_eq!(written["seconds"], json!(240));
    }

    #[test]
    fn the_document_rule_and_the_file_rule_are_one_rule() {
        // The host hands the engine the number from `permission_timeout_secs`; the route reports the number from
        // `read_permission_timeout`. If the two ever disagreed the row would show a value the engine does not use.
        for doc in [
            json!({}),
            json!({"permissionTimeoutSeconds": 30}),
            json!({"permissionTimeoutSeconds": 300}),
            json!({"permissionTimeoutSeconds": 3600}),
            json!({"permissionTimeoutSeconds": 0}),
            json!({"permissionTimeoutSeconds": -5}),
            json!({"permissionTimeoutSeconds": 3601}),
            json!({"permissionTimeoutSeconds": "300"}),
            json!({"permissionTimeoutSeconds": 12.5}),
            json!({"permissionTimeoutSeconds": null}),
            json!({"hooks": {"PreToolUse": []}}),
        ] {
            let (_t, p) = tmp();
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, doc.to_string()).unwrap();
            let route = read_permission_timeout(&p);
            let (secs, source) = permission_timeout_secs(&doc);
            assert_eq!(route["seconds"], json!(secs), "same number for {doc}");
            assert_eq!(route["source"], json!(source.as_str()), "same provenance for {doc}");
        }
    }

    #[test]
    fn a_missing_file_reads_as_the_default() {
        let (_t, p) = tmp();
        let v = read_permission_timeout(&p);
        assert_eq!(v["seconds"], json!(120));
        assert_eq!(v["source"], json!("default"));
        assert!(v.get("fault").is_none());
    }

    #[test]
    fn a_write_keeps_every_other_root_key() {
        let (_t, p) = tmp();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let original = json!({"hooks": {"PreToolUse": [{"matcher": "*"}]}, "theme": "dark", "permissionTimeoutSeconds": 300});
        std::fs::write(&p, serde_json::to_string_pretty(&original).unwrap()).unwrap();

        let stored = write_permission_timeout(&p, &json!(600)).unwrap();
        assert_eq!(stored["seconds"], json!(600));
        assert_eq!(stored["source"], json!("file"));
        assert_eq!(stored["ok"], json!(true));

        let after: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(after["permissionTimeoutSeconds"], json!(600));
        assert_eq!(after["hooks"], original["hooks"], "the hooks root key is untouched");
        assert_eq!(after["theme"], json!("dark"), "unrelated root keys survive");
    }

    #[test]
    fn out_of_range_is_refused_and_names_the_range_and_the_value() {
        let (_t, p) = tmp();
        for bad in [json!(0), json!(29), json!(3601), json!(-5)] {
            let (status, body) = write_permission_timeout(&p, &bad).unwrap_err();
            assert_eq!(status, 400);
            assert_eq!(body["fault"], json!("settings.permissionTimeout.outOfRange"));
            assert_eq!(body["given"], bad, "the refused value is echoed");
            assert_eq!(body["min"], json!(30));
            assert_eq!(body["max"], json!(3600));
        }
        assert!(!p.exists(), "a refused write must not create the file");
        // The bounds themselves are accepted.
        assert!(write_permission_timeout(&p, &json!(30)).is_ok());
        assert!(write_permission_timeout(&p, &json!(3600)).is_ok());
    }

    #[test]
    fn a_non_integer_is_refused_rather_than_coerced() {
        let (_t, p) = tmp();
        for bad in [json!("120"), json!(120.5), json!(true), json!(null)] {
            let (status, body) = write_permission_timeout(&p, &bad).unwrap_err();
            assert_eq!(status, 400);
            assert_eq!(body["fault"], json!("settings.permissionTimeout.notAnInteger"));
            assert_eq!(body["given"], bad);
        }
    }

    #[test]
    fn a_corrupt_file_is_not_replaced_and_reads_as_the_default_with_a_reason() {
        let (_t, p) = tmp();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{not json").unwrap();
        let v = read_permission_timeout(&p);
        assert_eq!(v["seconds"], json!(120));
        assert_eq!(v["source"], json!("default"));
        assert_eq!(v["fault"], json!("settings.invalidJson"));

        let (status, body) = write_permission_timeout(&p, &json!(300)).unwrap_err();
        assert_eq!(status, 409);
        assert_eq!(body["fault"], json!("settings.invalidJson"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{not json", "the file is left exactly as it was");
    }

    #[test]
    fn a_value_the_engine_would_ignore_is_reported_as_the_default_with_the_reason() {
        let (_t, p) = tmp();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, json!({"permissionTimeoutSeconds": "300"}).to_string()).unwrap();
        let v = read_permission_timeout(&p);
        assert_eq!(v["seconds"], json!(120), "a string is not an integer, and the engine uses the default");
        assert_eq!(v["source"], json!("default"));
        assert_eq!(v["fault"], json!("settings.permissionTimeout.unusable"));
        assert_eq!(v["given"], json!("300"));
    }

    #[test]
    fn the_answer_is_what_the_file_holds_not_what_was_asked_for() {
        // A write that lands but cannot be read back would otherwise report success with the requested number.
        let (_t, p) = tmp();
        write_permission_timeout(&p, &json!(240)).unwrap();
        let read_back = read_permission_timeout(&p);
        assert_eq!(read_back["seconds"], json!(240));
        assert_eq!(read_back["source"], json!("file"));
    }
}
