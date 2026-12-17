//! JNI entry points for the Android app (`app.v2open.core.V2Core`).
//! They wrap the same C ABI the macOS app uses, so both apps share one RPC surface.

use jni::objects::{GlobalRef, JClass, JString, JValue};
use jni::sys::{jint, jstring};
use jni::{JNIEnv, JavaVM};
use std::ffi::{CStr, CString};
use std::sync::OnceLock;

static JVM: OnceLock<JavaVM> = OnceLock::new();
/// `app.v2open.core.V2Core`, looked up on the Java thread of `init`: core threads can't find
/// app classes with `FindClass` (they only see the system class loader).
static CORE_CLASS: OnceLock<GlobalRef> = OnceLock::new();

/// What [`protect`] did with a socket.
#[derive(Debug, PartialEq, Eq)]
pub enum Protect {
    /// The socket now goes around the VPN.
    Done,
    /// No VPN is up: nothing to go around.
    NoVpn,
    /// The VPN is up but the socket could not leave it.
    Failed,
}

/// Keeps a core socket out of the app's own VPN (`VpnService.protect` through
/// `V2Core.protect`). Inside the VPN, sing-box's tun stack completes every TCP handshake (and
/// answers ICMP) itself, so a ping measured there was a fake 1-5 ms for any config, even a
/// subscription's "username" placeholder.
pub fn protect(fd: i32) -> Protect {
    let (Some(vm), Some(class)) = (JVM.get(), CORE_CLASS.get()) else { return Protect::NoVpn };
    let Ok(mut env) = vm.attach_current_thread_as_daemon() else { return Protect::Failed };
    let class: &JClass = class.as_obj().into();
    let result = env.call_static_method(class, "protect", "(I)I", &[JValue::Int(fd)]).and_then(|v| v.i());
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    match result {
        Ok(0) => Protect::NoVpn,
        Ok(1) => Protect::Done,
        _ => Protect::Failed,
    }
}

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
    if let Ok(vm) = env.get_java_vm() {
        let _ = JVM.set(vm);
    }
    if let Ok(class) = env.find_class("app/v2open/core/V2Core").and_then(|c| env.new_global_ref(c)) {
        let _ = CORE_CLASS.set(class);
    }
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
