//! Kotlin: ai.reev.runtime.ReevNative { external fun start(cfgJson:String):String; stop(); state():String }
#![allow(unsafe_code)]
use crate::ffi;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jstring;
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_start(mut env: JNIEnv, _c: JClass, cfg: JString) -> jstring {
    let s: String = env.get_string(&cfg).map(Into::into).unwrap_or_default();
    env.new_string(ffi::start_json(&s)).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_stop(_env: JNIEnv, _c: JClass) {
    ffi::stop_all();
}

#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_state(env: JNIEnv, _c: JClass) -> jstring {
    env.new_string(ffi::state_json()).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_selftest(env: JNIEnv, _c: JClass) -> jstring {
    env.new_string(ffi::selftest_json()).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Kotlin `ReevNative.browserAttach(host: ReevBrowserHost?)`: requests go to `host.handleLine(line: String)`.
/// Pass null to detach (the engine side then times out instead of hanging).
#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_browserAttach(env: JNIEnv, _c: JClass, host: JObject) {
    use crate::browser_bridge::global;
    if host.as_raw().is_null() {
        global().set_request_sink(None);
        return;
    }
    let (Ok(vm), Ok(gref)) = (env.get_java_vm(), env.new_global_ref(&host)) else { return };
    let gref: GlobalRef = gref;
    global().set_request_sink(Some(std::sync::Arc::new(move |line: &str| {
        // runs on an engine thread: attach, call the Kotlin handler, never let a JNI error unwind
        let Ok(mut e) = vm.attach_current_thread() else { return };
        let Ok(js) = e.new_string(line) else { return };
        let _ = e.call_method(&gref, "handleLine", "(Ljava/lang/String;)V", &[JValue::Object(&js)]);
        if e.exception_check().unwrap_or(false) {
            let _ = e.exception_clear();
        }
    })));
}

/// Kotlin `ReevNative.answerInteraction(requestId: String, optionId: String): String`:
/// `{"ok":true,"result":{}}` or `{"ok":false,"code","message"}`. Answers one pending permission /
/// user-input interaction through the same door the WebSocket uses; see `ffi::answer_interaction_json`
/// for why it is this narrow and what it does not check itself.
#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_answerInteraction(mut env: JNIEnv, _c: JClass, request_id: JString, option_id: JString) -> jstring {
    let req: String = env.get_string(&request_id).map(Into::into).unwrap_or_default();
    let opt: String = env.get_string(&option_id).map(Into::into).unwrap_or_default();
    env.new_string(ffi::answer_interaction_json(&req, &opt)).map(|j| j.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Kotlin `ReevNative.browserReply(line: String)`: one `REEV_BROWSER_RES {...}` line from the host.
#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_browserReply(mut env: JNIEnv, _c: JClass, line: JString) {
    let s: String = env.get_string(&line).map(Into::into).unwrap_or_default();
    crate::browser_bridge::global().deliver_response(&s);
}

/// Kotlin `ReevNative.setNotifier(l: ReevNotifyListener?)`: calls `l.onNotification(json: String)` with
/// `{"kind":"approvalNeeded|runCompleted","sessionId","interactionId"?,"phase"?}` (ids only, no titles or command text).
/// Pass null to detach. Calls come from one worker thread, never from the hub lock.
#[no_mangle]
pub extern "system" fn Java_ai_reev_runtime_ReevNative_setNotifier(env: JNIEnv, _c: JClass, l: JObject) {
    use crate::notify_bridge::global;
    if l.as_raw().is_null() {
        global().set_sink(None);
        return;
    }
    let (Ok(vm), Ok(gref)) = (env.get_java_vm(), env.new_global_ref(&l)) else { return };
    let gref: GlobalRef = gref;
    global().set_sink(Some(std::sync::Arc::new(move |line: &str| {
        let Ok(mut e) = vm.attach_current_thread() else { return };
        let Ok(js) = e.new_string(line) else { return };
        let _ = e.call_method(&gref, "onNotification", "(Ljava/lang/String;)V", &[JValue::Object(&js)]);
        if e.exception_check().unwrap_or(false) {
            let _ = e.exception_clear();
        }
    })));
}
