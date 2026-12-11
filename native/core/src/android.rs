//! JNI entry points for the Android app (`app.v2open.core.V2Core`).
//! They wrap the same C ABI the macOS app uses, so both apps share one RPC surface.

use jni::objects::{JClass, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use std::ffi::{CStr, CString};

fn read(env: &mut JNIEnv, value: &JString) -> CString {
    let text: String = env.get_string(value).map(Into::into).unwrap_or_default();
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

#[no_mangle]
pub extern "system" fn Java_app_v2open_core_V2Core_init(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    singbox: JString,
    rules: JString,
) -> jint {
    let data = read(&mut env, &data_dir);
    let bin = read(&mut env, &singbox);
    let rule_dir = read(&mut env, &rules);
    crate::v2_init(data.as_ptr(), bin.as_ptr(), rule_dir.as_ptr())
}

#[no_mangle]
pub extern "system" fn Java_app_v2open_core_V2Core_call(
    mut env: JNIEnv,
    _class: JClass,
    method: JString,
    args: JString,
) -> jstring {
    let method = read(&mut env, &method);
    let args = read(&mut env, &args);
    let raw = crate::v2_call(method.as_ptr(), args.as_ptr());
    let reply = unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned();
    crate::v2_free(raw);
    env.new_string(reply).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
