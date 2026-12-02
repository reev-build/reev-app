//! Kotlin: ai.reev.runtime.ReevNative { external fun start(cfgJson:String):String; stop(); state():String }
#![allow(unsafe_code)]
use crate::ffi;
use jni::objects::{JClass, JString};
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
