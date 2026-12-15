//! Prompt shaping for the session: applying the model's own
//! chat template and rendering tokens back to text pieces.
//! Both were methods on the bridge's session in the C++ original;
//! here they are free functions over the raw handles so session.rs
//! keeps only the session lifecycle and the decode loop.

use std::ffi::CString;

use pa_config::Settings;

use crate::sys;

/// Apply the model's own chat template (system + user,
/// generation prompt on). Returns an empty vector when the
/// model has no template or the text cannot be a C string, so
/// the caller falls back to the raw user text, as the bridge
/// did.
pub(crate) fn format_prompt(
    model: *mut sys::LlamaModel,
    user_text: &[u8],
    settings: &Settings,
) -> Vec<u8> {
    let tmpl = unsafe { sys::llama_model_chat_template(model, std::ptr::null()) };
    if tmpl.is_null() {
        return Vec::new();
    }
    let (Ok(system), Ok(user)) = (
        CString::new(settings.system_prompt.as_str()),
        CString::new(user_text),
    ) else {
        return Vec::new();
    };
    let msgs = [
        sys::LlamaChatMessage {
            role: c"system".as_ptr(),
            content: system.as_ptr(),
        },
        sys::LlamaChatMessage {
            role: c"user".as_ptr(),
            content: user.as_ptr(),
        },
    ];
    let need = unsafe {
        sys::llama_chat_apply_template(tmpl, msgs.as_ptr(), 2, true, std::ptr::null_mut(), 0)
    };
    if need <= 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; need as usize];
    let written = unsafe {
        sys::llama_chat_apply_template(
            tmpl,
            msgs.as_ptr(),
            2,
            true,
            buf.as_mut_ptr() as *mut std::ffi::c_char,
            need,
        )
    };
    if written <= 0 {
        return Vec::new();
    }
    // The bridge read the buffer back as a C string.
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    buf.truncate(end);
    buf
}

/// Render one token to its piece bytes.
pub(crate) fn token_piece(
    vocab: *const sys::LlamaVocab,
    token: sys::LlamaToken,
) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; 256];
    let mut n = unsafe {
        sys::llama_token_to_piece(
            vocab,
            token,
            buf.as_mut_ptr() as *mut std::ffi::c_char,
            buf.len() as i32,
            0,
            true,
        )
    };
    if n < 0 {
        buf.resize((-n) as usize, 0);
        n = unsafe {
            sys::llama_token_to_piece(
                vocab,
                token,
                buf.as_mut_ptr() as *mut std::ffi::c_char,
                buf.len() as i32,
                0,
                true,
            )
        };
        if n < 0 {
            return None;
        }
    }
    buf.truncate(n as usize);
    Some(buf)
}
