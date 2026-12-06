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

/// Answer one pending permission / user-input interaction, and nothing else.
///
/// The only door the Android service has into the hub, and it is deliberately narrow: it cannot name a
/// command, and its whole parameter space is two ids. It routes into the same `dispatch` the WebSocket
/// uses, so `resolveInteraction` -> `resolve_interaction` -> `Engine::respond` is the one path an answer
/// can take, with the same `unknownCommand` gate and the same validation: an optionId that is not one of
/// that request's own `permission_options` is refused (`proto.invalidPayload`) and the request is put
/// back, and a requestId that is not pending is refused with `fault.session.interactionNotPending`.
/// Nothing here re-implements either check.
pub fn answer_interaction_json(request_id: &str, option_id: &str) -> String {
    let g = crate::lock_recover(&RUNTIME);
    let Some(r) = g.as_ref() else {
        return serde_json::json!({"ok": false, "code": "fault.runtime.notStarted", "message": "the hub is not running"}).to_string();
    };
    let params = serde_json::json!({"requestId": request_id, "answer": {"optionId": option_id}});
    match r.registry().dispatch("host/zcode-session/resolveInteraction", params) {
        Some(Ok(v)) => serde_json::json!({"ok": true, "result": v}).to_string(),
        Some(Err((code, message))) => serde_json::json!({"ok": false, "code": code, "message": message}).to_string(),
        None => serde_json::json!({"ok": false, "code": "fault.session.unsupported", "message": "resolveInteraction is not on this build's registry"}).to_string(),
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
