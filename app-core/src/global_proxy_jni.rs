//! The global proxy `Core` JNI export (KG13, 0.36.73):
//! one thin wire over pa-global-proxy.
//!
//! The shell's Global proxy editor asks the core to
//! validate a draft setting before it saves, so the
//! validation rule lives in exactly one place
//! (pa-global-proxy) and the Java editor and any future
//! Rust transport refuse the same drafts. The arguments
//! include the proxy password; it is used for the length
//! and character checks only, never logged, never echoed
//! back: the return value is the validation message, or
//! an empty string when the draft is usable. The diag
//! line written here carries the event name plus mode and
//! type words only, on the same Beacon channel as the
//! rest of the app.

use jni::objects::{JClass, JString};
use jni::sys::jint;
use jni::JNIEnv;
use pa_global_proxy::{ProviderProxy, ProxyMode, ProxyType};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

fn mode_of(word: &str) -> ProxyMode {
    match word {
        "DIRECT" => ProxyMode::Direct,
        "CUSTOM" => ProxyMode::Custom,
        _ => ProxyMode::Inherit,
    }
}

fn type_of(word: &str) -> ProxyType {
    if word == "SOCKS5" {
        ProxyType::Socks5
    } else {
        ProxyType::Http
    }
}

/// `nativeGlobalProxyError(String mode, String type,
/// String host, int port, String username, String
/// password)`: the first validation problem with the
/// draft, or an empty string when it is usable.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeGlobalProxyError<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    mode: JString<'local>,
    proxy_type: JString<'local>,
    host: JString<'local>,
    port: jint,
    username: JString<'local>,
    password: JString<'local>,
) -> JString<'local> {
    let proxy = ProviderProxy {
        mode: mode_of(&jstring_to_string(&mut env, &mode)),
        proxy_type: type_of(&jstring_to_string(&mut env, &proxy_type)),
        host: jstring_to_string(&mut env, &host),
        port: if port < 0 { 0 } else { port as u32 },
        username: jstring_to_string(&mut env, &username),
        password: jstring_to_string(&mut env, &password),
    };
    let settings = state::settings_or_default();
    let error = proxy.error(&settings).unwrap_or_default();
    if !error.is_empty() {
        state::diag_log(&pa_global_proxy::diag_line(
            pa_global_proxy::EVENT_PROXY_REFUSED,
            &proxy,
        ));
    }
    string_to_jstring(&mut env, &error)
}
