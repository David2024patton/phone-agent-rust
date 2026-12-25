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
    format_prompt_thinking(model, user_text, settings, None)
}

/// `format_prompt` with a resolved thinking instruction for
/// the turn (NG10 R3b). When the instruction is present and
/// the model's template declares enable_thinking support,
/// the prompt renders through the common layer's jinja path
/// (the pa_chat_templates shim) with the flag set, which is
/// the one road by which the flag reaches a local model's
/// prompt. When there is no instruction, the template does
/// not declare the variable, or the shim cannot render, the
/// classic template path below runs unchanged: a model whose
/// template has no thinking variable behaves exactly as it
/// did before this release, and nothing claims otherwise.
pub(crate) fn format_prompt_thinking(
    model: *mut sys::LlamaModel,
    user_text: &[u8],
    settings: &Settings,
    enable_thinking: Option<bool>,
) -> Vec<u8> {
    if let Some(enabled) = enable_thinking {
        if let Some(rendered) = render_with_thinking(model, user_text, settings, enabled) {
            return rendered;
        }
    }
    format_prompt_classic(model, user_text, settings)
}

/// The jinja render through the shim, or None when the
/// model's template does not support the thinking variable
/// or the render fails. Support is asked of the engine
/// itself on every call: the answer is a property of the
/// loaded model's template, never of a catalog or a guess.
fn render_with_thinking(
    model: *mut sys::LlamaModel,
    user_text: &[u8],
    settings: &Settings,
    enabled: bool,
) -> Option<Vec<u8>> {
    let support = unsafe { sys::pa_chat_templates_support_thinking(model) };
    if support != 1 {
        return None;
    }
    let system = CString::new(settings.system_prompt.as_str()).ok()?;
    let user = CString::new(user_text).ok()?;
    let need = unsafe {
        sys::pa_chat_templates_apply_thinking(
            model,
            system.as_ptr(),
            user.as_ptr(),
            i32::from(enabled),
            std::ptr::null_mut(),
            0,
        )
    };
    if need <= 0 {
        return None;
    }
    let mut buf = vec![0u8; need as usize + 1];
    let written = unsafe {
        sys::pa_chat_templates_apply_thinking(
            model,
            system.as_ptr(),
            user.as_ptr(),
            i32::from(enabled),
            buf.as_mut_ptr() as *mut std::ffi::c_char,
            buf.len() as i32,
        )
    };
    if written != need {
        return None;
    }
    buf.truncate(need as usize);
    Some(buf)
}

/// True when a rendered prompt, ignoring trailing
/// whitespace, ends with an opening think tag: the model
/// continues inside the block (the prefill shape the
/// original's bridge watches for on its own renders).
pub(crate) fn prompt_ends_inside_think(prompt: &[u8]) -> bool {
    let mut end = prompt.len();
    while end > 0 && prompt[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    prompt[..end].ends_with(b"<think>")
}

fn format_prompt_classic(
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
