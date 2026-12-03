//! C ABI (also used by Dart FFI): all strings are UTF-8 JSON, returned strings are
//! owned by the caller and released with `reev_free_string`.
//! start(configJson) -> {"ok":true,"port":N,"token":"..."} | {"ok":false,"error":"..."}
#![allow(unsafe_code)]
use crate::{HubRuntime, StartConfig};
use std::ffi::{c_char, CStr, CString};
use std::sync::Mutex;

static RUNTIME: Mutex<Option<HubRuntime>> = Mutex::new(None);

pub fn start_json(cfg: &str) -> String {
    let cfg: StartConfig = match serde_json::from_str(cfg) {
        Ok(c) => c,
        Err(e) => return serde_json::json!({"ok": false, "error": format!("bad config: {e}")}).to_string(),
    };
    let mut g = crate::lock_recover(&RUNTIME);
    if let Some(r) = g.as_ref() {
        return serde_json::json!({"ok": true, "port": r.info.port, "token": r.info.token, "already": true}).to_string();
    }
    match HubRuntime::start(cfg) {
        Ok(r) => {
            let out = serde_json::json!({"ok": true, "port": r.info.port, "token": r.info.token}).to_string();
            *g = Some(r);
            out
        }
        Err(e) => serde_json::json!({"ok": false, "error": e}).to_string(),
    }
}

pub fn stop_all() {
    if let Some(mut r) = crate::lock_recover(&RUNTIME).take() {
        r.stop();
    }
}

pub fn state_json() -> String {
    match crate::lock_recover(&RUNTIME).as_ref() {
        Some(r) => {
            let reg = r.registry();
            let get = |m: &str| reg.dispatch(m, serde_json::json!({})).and_then(Result::ok);
            let mut v = get("host/runtime/getState")
                .unwrap_or_else(|| serde_json::json!({"state":"stopped"}));
            // diagnostics for the smoke app / logcat: last log lines of the node process
            if let (Some(o), Some(t)) = (v.as_object_mut(), get("host/runtime/getTail")) {
                let lines = t.get("lines").and_then(|l| l.as_array()).cloned().unwrap_or_default();
                let keep = lines.len().saturating_sub(15);
                o.insert("tail".into(), serde_json::Value::Array(lines[keep..].to_vec()));
            }
            v.to_string()
        }
        None => "{\"state\":\"stopped\",\"phase\":\"\",\"detail\":\"\"}".into(),
    }
}

pub fn selftest_json() -> String {
    match crate::lock_recover(&RUNTIME).as_ref() {
        Some(r) => r.selftest(),
        None => "{\"ok\":false,\"error\":\"not started\"}".into(),
    }
}

fn to_c(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).map(CString::into_raw).unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `cfg` must be a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn reev_start(cfg: *const c_char) -> *mut c_char {
    if cfg.is_null() {
        return to_c(serde_json::json!({"ok": false, "error": "null config"}).to_string());
    }
    let s = unsafe { CStr::from_ptr(cfg) }.to_string_lossy().into_owned();
    to_c(start_json(&s))
}

#[no_mangle]
pub extern "C" fn reev_selftest() -> *mut c_char {
    to_c(selftest_json())
}

#[no_mangle]
pub extern "C" fn reev_stop() {
    stop_all();
}

#[no_mangle]
pub extern "C" fn reev_state() -> *mut c_char {
    to_c(state_json())
}

/// # Safety
/// `p` must come from a `reev_*` function and be freed once.
#[no_mangle]
pub unsafe extern "C" fn reev_free_string(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) });
    }
}
